//! Out-of-process Language Server Protocol coverage for every advertised
//! Neume editor feature.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Session {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Session {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_neume-lsp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("launch neume-lsp");
        let input = child.stdin.take().expect("server stdin");
        let output = BufReader::new(child.stdout.take().expect("server stdout"));
        Self {
            child,
            input,
            output,
        }
    }

    fn send(&mut self, message: &Value) {
        let body = serde_json::to_vec(message).expect("serialize request");
        write!(self.input, "Content-Length: {}\r\n\r\n", body.len()).expect("write request header");
        self.input.write_all(&body).expect("write request body");
        self.input.flush().expect("flush request");
    }

    fn read(&mut self) -> Value {
        let mut length = None;
        loop {
            let mut header = String::new();
            self.output.read_line(&mut header).expect("read header");
            if header == "\r\n" {
                break;
            }
            let (name, value) = header.split_once(':').expect("valid header");
            if name.eq_ignore_ascii_case("Content-Length") {
                length = Some(value.trim().parse::<usize>().expect("content length"));
            }
        }
        let mut body = vec![0; length.expect("Content-Length")];
        self.output.read_exact(&mut body).expect("read body");
        serde_json::from_slice(&body).expect("valid JSON response")
    }

    fn request(&mut self, id: i64, method: &str, params: &Value) -> Value {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }));
        loop {
            let message = self.read();
            if message.get("id") == Some(&json!(id)) {
                return message;
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn out_of_process_session_exercises_every_advertised_feature() {
    let mut session = Session::start();
    let initialized = session.request(
        1,
        "initialize",
        &json!({"capabilities": {}, "rootUri": Value::Null}),
    );
    let capabilities = &initialized["result"]["capabilities"];
    for key in [
        "hoverProvider",
        "completionProvider",
        "definitionProvider",
        "referencesProvider",
        "renameProvider",
        "documentFormattingProvider",
        "semanticTokensProvider",
    ] {
        assert!(!capabilities[key].is_null(), "missing capability {key}");
    }
    assert_eq!(capabilities["experimental"]["neumeProjectMetadata"], true);

    let uri = "file:///tmp/session.neu";
    let source = "id(x: T) = x\nanswer = id(7)\n";
    session.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": uri,
                "languageId": "neume",
                "version": 1,
                "text": source
            }
        }
    }));
    let diagnostics = session.read();
    assert_eq!(diagnostics["method"], "textDocument/publishDiagnostics");
    assert_eq!(diagnostics["params"]["version"], 1);

    let position = json!({"line": 1, "character": 10});
    let document = json!({"uri": uri});
    let hover = session.request(
        2,
        "textDocument/hover",
        &json!({"textDocument": document, "position": position}),
    );
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|value| value.contains("Stable core identity")),
        "unexpected hover response: {hover}"
    );

    let completion = session.request(
        3,
        "textDocument/completion",
        &json!({"textDocument": document, "position": position}),
    );
    assert!(
        completion["result"]["items"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["label"] == "id"))
    );
    assert!(
        completion["result"]["items"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| !item["data"]["package"].is_null()))
    );

    let definition = session.request(
        4,
        "textDocument/definition",
        &json!({"textDocument": document, "position": position}),
    );
    assert_eq!(definition["result"]["uri"], uri);

    let references = session.request(
        5,
        "textDocument/references",
        &json!({
            "textDocument": document,
            "position": position,
            "context": {"includeDeclaration": true}
        }),
    );
    assert_eq!(references["result"].as_array().map(Vec::len), Some(2));

    let rename = session.request(
        6,
        "textDocument/rename",
        &json!({
            "textDocument": document,
            "position": position,
            "newName": "theme"
        }),
    );
    assert_eq!(
        rename["result"]["changes"][uri].as_array().map(Vec::len),
        Some(2)
    );

    let formatting = session.request(
        7,
        "textDocument/formatting",
        &json!({"textDocument": document, "options": {"tabSize": 2, "insertSpaces": true}}),
    );
    assert!(formatting["result"].is_array());

    let semantic = session.request(
        8,
        "textDocument/semanticTokens/full",
        &json!({"textDocument": document}),
    );
    assert!(
        semantic["result"]["data"]
            .as_array()
            .is_some_and(|data| !data.is_empty() && data.len() % 5 == 0)
    );

    let help = session.request(
        9,
        "neume/packageHelp",
        &json!({"package": "org.neume.tonal.western"}),
    );
    assert_eq!(
        help["result"]["packages"][0]["id"],
        "org.neume.tonal.western"
    );
    assert!(
        help["result"]["packages"][0]["components"]
            .as_array()
            .is_some_and(|components| !components.is_empty())
    );

    let project_directory = tempfile::tempdir().expect("project metadata fixture");
    let specification = project_directory.path().join("piece.neume-spec.toml");
    std::fs::write(&specification, "schema_version = 1\n").expect("write project specification");
    let project = session.request(
        10,
        "neume/projectMetadata",
        &json!({"specification": specification}),
    );
    assert_eq!(project["result"]["specification"]["schema_version"], 1);
    assert_eq!(project["result"]["lock_status"], "not_supplied");

    let shutdown = session.request(11, "shutdown", &Value::Null);
    assert!(shutdown["result"].is_null());
    session.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
    assert!(session.child.wait().expect("wait for server").success());
}
