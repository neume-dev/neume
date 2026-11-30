//! Out-of-process Language Server Protocol coverage for every advertised
//! Neume editor feature.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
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

struct LockedProjectFixture {
    _directory: tempfile::TempDir,
    specification: PathBuf,
    lock: PathBuf,
    main: PathBuf,
    module: PathBuf,
}

fn locked_project_fixture() -> LockedProjectFixture {
    let directory = tempfile::Builder::new()
        .prefix("Neume # % ")
        .tempdir()
        .expect("locked project fixture");
    let modules = directory.path().join("modules");
    let extensions = directory.path().join("extensions");
    std::fs::create_dir(&modules).unwrap();
    std::fs::create_dir(&extensions).unwrap();
    let module = modules.join("shared.neu");
    std::fs::write(
        &module,
        "let shared_motif = \"60 64\"\nlet private_motif = \"67\"\nexport shared_motif\n",
    )
    .unwrap();
    std::fs::write(extensions.join("echo.wasm"), b"metadata-only bytes").unwrap();
    std::fs::write(
        extensions.join("echo.toml"),
        "schema_version = 1\n[[transforms]]\nname = 'echo'\n",
    )
    .unwrap();
    let specification = directory.path().join("piece.neume-spec.toml");
    std::fs::write(
        &specification,
        "schema_version = 2\n\
         [[module_roots]]\n\
         id = 'modules'\n\
         path = 'modules'\n\
         license = 'MIT'\n\
         [[components]]\n\
         id = 'org.example.echo'\n\
         component = 'extensions/echo.wasm'\n\
         manifest = 'extensions/echo.toml'\n\
         license = 'Apache-2.0'\n\
         permissions = ['project-events']\n",
    )
    .unwrap();
    let lock = directory.path().join("piece.neume-lock.json");
    let resolved = neume_project::generate_lock(&specification).unwrap();
    neume_project::save_lock(&lock, &resolved).unwrap();
    let main = directory.path().join("main.neu");
    std::fs::write(&main, "import 'shared'\nanswer = shared_motif\n").unwrap();
    LockedProjectFixture {
        _directory: directory,
        specification,
        lock,
        main,
        module,
    }
}

fn file_uri(path: &Path) -> String {
    url::Url::from_file_path(path.canonicalize().unwrap())
        .unwrap()
        .into()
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
    std::fs::write(&specification, "schema_version = 2\n").expect("write project specification");
    let project = session.request(
        10,
        "neume/projectMetadata",
        &json!({"specification": specification}),
    );
    assert_eq!(project["result"]["specification"]["schema_version"], 2);
    assert_eq!(project["result"]["lock_status"], "not_supplied");

    let shutdown = session.request(11, "shutdown", &Value::Null);
    assert!(shutdown["result"].is_null());
    session.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
    assert!(session.child.wait().expect("wait for server").success());
}

#[test]
fn locked_project_indexes_unopened_imports_and_reports_failures_atomically() {
    let fixture = locked_project_fixture();
    let mut session = Session::start();
    let initialized = session.request(
        1,
        "initialize",
        &json!({"capabilities": {}, "rootUri": Value::Null}),
    );
    assert_eq!(
        initialized["result"]["capabilities"]["experimental"]["neumeProjectIndex"],
        true
    );

    let indexed = session.request(
        2,
        "neume/projectMetadata",
        &json!({
            "specification": fixture.specification,
            "lock": fixture.lock
        }),
    );
    assert_eq!(indexed["result"]["workspace_index"]["status"], "verified");
    let extension = &indexed["result"]["workspace_index"]["wasm_components"][0];
    assert_eq!(extension["kind"], "wasm_component");
    assert_eq!(extension["origin"]["manifest"], "extensions/echo.toml");
    assert_eq!(extension["version"]["manifest_schema"], 1);
    assert_eq!(extension["license"], "Apache-2.0");
    assert_eq!(extension["permissions"][0], "project-events");
    assert_eq!(extension["trust"], "locked_requires_bounded_activation");

    let uri = file_uri(&fixture.main);
    session.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {"textDocument": {
            "uri": uri,
            "languageId": "neume",
            "version": 1,
            "text": std::fs::read_to_string(&fixture.main).unwrap()
        }}
    }));
    let diagnostics = session.read();
    assert_eq!(diagnostics["method"], "textDocument/publishDiagnostics");

    let completion = session.request(
        3,
        "textDocument/completion",
        &json!({
            "textDocument": {"uri": uri},
            "position": {"line": 1, "character": 10}
        }),
    );
    let items = completion["result"]["items"].as_array().unwrap();
    assert!(items.iter().any(|item| item["label"] == "shared_motif"));
    assert!(!items.iter().any(|item| item["label"] == "private_motif"));
    assert!(items.iter().any(|item| {
        item["label"] == "echo"
            && item["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains("activation required"))
    }));

    let definition = session.request(
        4,
        "textDocument/definition",
        &json!({
            "textDocument": {"uri": uri},
            "position": {"line": 1, "character": 10}
        }),
    );
    let target = definition["result"]["uri"].as_str().unwrap();
    assert!(target.contains("%20%23%20%25%20"));
    let target = url::Url::parse(target).unwrap();
    assert_eq!(target.scheme(), "file");
    assert_eq!(
        target.to_file_path().unwrap().canonicalize().unwrap(),
        fixture.module.canonicalize().unwrap()
    );

    std::fs::write(&fixture.module, "let stale = \"61\"\n").unwrap();
    let stale = session.request(
        5,
        "neume/projectMetadata",
        &json!({
            "specification": fixture.specification,
            "lock": fixture.lock
        }),
    );
    assert_eq!(stale["error"]["code"], -32020);

    let malformed_lock = fixture
        .specification
        .parent()
        .unwrap()
        .join("malformed.neume-lock.json");
    std::fs::write(&malformed_lock, "{not json").unwrap();
    let malformed = session.request(
        6,
        "neume/projectMetadata",
        &json!({
            "specification": fixture.specification,
            "lock": malformed_lock
        }),
    );
    assert_eq!(malformed["error"]["code"], -32020);

    let retained = session.request(
        7,
        "textDocument/completion",
        &json!({
            "textDocument": {"uri": uri},
            "position": {"line": 1, "character": 10}
        }),
    );
    assert!(
        retained["result"]["items"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["label"] == "shared_motif"))
    );

    let shutdown = session.request(8, "shutdown", &Value::Null);
    assert!(shutdown["result"].is_null());
    session.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
    assert!(session.child.wait().expect("wait for server").success());
}
