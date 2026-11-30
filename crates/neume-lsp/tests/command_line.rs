//! Command-line probes for release and editor-client startup checks.

use std::process::Command;

#[test]
fn version_is_available_without_starting_a_protocol_session() {
    let output = Command::new(env!("CARGO_BIN_EXE_neume-lsp"))
        .arg("--version")
        .output()
        .expect("run neume-lsp --version");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        format!("neume-lsp {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn unknown_arguments_fail_before_protocol_startup() {
    let output = Command::new(env!("CARGO_BIN_EXE_neume-lsp"))
        .arg("--unknown")
        .output()
        .expect("run neume-lsp with an unknown option");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .expect("UTF-8 stderr")
            .contains("unexpected argument")
    );
}
