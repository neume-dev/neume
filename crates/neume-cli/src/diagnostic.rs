//! One concurrency-safe diagnostic and stderr record authority for the CLI.

use std::cell::Cell;
use std::io::Write as _;

use serde_json::{Value, json};

use crate::{CliError, DiagnosticFormat};

/// Current JSON diagnostic schema generation.
pub const DIAGNOSTIC_SCHEMA_VERSION: u32 = 1;

thread_local! {
    static FORMAT: Cell<DiagnosticFormat> = const { Cell::new(DiagnosticFormat::Text) };
}

/// Configure diagnostics for the current command thread.
pub(crate) fn set_format(format: DiagnosticFormat) {
    FORMAT.set(format);
}

/// Return the current command thread's diagnostic format.
#[must_use]
pub(crate) fn format() -> DiagnosticFormat {
    FORMAT.get()
}

/// Whether direct terminal animation is safe for the current command.
#[must_use]
pub(crate) fn permits_terminal_animation() -> bool {
    format() == DiagnosticFormat::Text
}

/// Explicit writer for every CLI diagnostic and complete stderr record.
///
/// The selected format is a value, so clap failures can use the same authority
/// before a [`crate::Cli`] exists. Command handlers use [`Self::current`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagnosticEmitter {
    format: DiagnosticFormat,
}

impl DiagnosticEmitter {
    /// Construct an emitter for an explicitly selected format.
    #[must_use]
    pub const fn new(format: DiagnosticFormat) -> Self {
        Self { format }
    }

    /// Construct an emitter using the current command thread's format.
    #[must_use]
    pub fn current() -> Self {
        Self::new(format())
    }

    /// Emit one clap argument failure.
    pub fn clap_error(self, error: &clap::Error, exit_code: i32) {
        let message = error.to_string();
        self.record(
            message.trim_end(),
            &json!({
                "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
                "record": "argument_error",
                "severity": "error",
                "kind": format!("{:?}", error.kind()).to_ascii_lowercase(),
                "exit_code": exit_code,
                "message": message.clone(),
            }),
        );
    }

    /// Emit one terminal [`CliError`].
    pub fn cli_error(self, error: &CliError, exit_code: i32) {
        self.record(
            &format!("error: {error}"),
            &json!({
                "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
                "record": "error",
                "severity": "error",
                "kind": error.kind(),
                "exit_code": exit_code,
                "message": error.to_string(),
            }),
        );
    }

    /// Emit one rich DSL source diagnostic.
    pub fn source(self, diagnostic: &neume_dsl::diagnostic::Diagnostic) {
        self.record(&diagnostic.render(), &source_json(diagnostic));
    }

    /// Emit one nonfatal diagnostic with a stable machine-readable kind.
    pub fn warning(self, kind: &'static str, message: impl Into<String>) {
        self.warning_with_details(kind, message, &Value::Null);
    }

    /// Emit one nonfatal diagnostic with typed projection details.
    pub fn warning_with_details(
        self,
        kind: &'static str,
        message: impl Into<String>,
        details: &Value,
    ) {
        let message = message.into();
        self.record(
            &message,
            &json!({
                "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
                "record": "diagnostic",
                "severity": "warning",
                "kind": kind,
                "message": message.clone(),
                "details": details,
            }),
        );
    }

    /// Emit one informational stderr record.
    pub fn status(self, kind: &'static str, message: impl Into<String>) {
        self.status_with_details(kind, message, &Value::Null);
    }

    /// Emit one informational stderr record with typed projection details.
    pub fn status_with_details(
        self,
        kind: &'static str,
        message: impl Into<String>,
        details: &Value,
    ) {
        let message = message.into();
        self.record(
            &message,
            &json!({
                "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
                "record": "status",
                "severity": "info",
                "kind": kind,
                "message": message.clone(),
                "details": details,
            }),
        );
    }

    fn record(self, text: &str, json: &Value) {
        write_line(&self.render_line(text, json));
    }

    fn render_line(self, text: &str, json: &Value) -> Vec<u8> {
        match self.format {
            DiagnosticFormat::Text => text.as_bytes().to_vec(),
            DiagnosticFormat::Json => {
                serde_json::to_vec(&json).expect("diagnostic JSON values must serialize")
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn status_line_for_test(self, kind: &'static str, message: &str) -> Vec<u8> {
        let mut line = self.render_line(
            message,
            &json!({
                "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
                "record": "status",
                "severity": "info",
                "kind": kind,
                "message": message,
                "details": Value::Null,
            }),
        );
        line.push(b'\n');
        line
    }
}

fn write_line(line: &[u8]) {
    let stderr = std::io::stderr();
    let mut stderr = stderr.lock();
    let _ = stderr.write_all(line);
    let _ = stderr.write_all(b"\n");
}

/// Render one source diagnostic as a stable versioned JSON record.
#[must_use]
pub fn source_json(diagnostic: &neume_dsl::diagnostic::Diagnostic) -> Value {
    use neume_dsl::diagnostic::Severity;
    json!({
        "schema_version": DIAGNOSTIC_SCHEMA_VERSION,
        "record": "diagnostic",
        "severity": match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        "code": diagnostic.code.0,
        "message": diagnostic.message,
        "path": diagnostic.path,
        "location": {
            "byte": diagnostic.byte,
            "row": diagnostic.row,
            "column": diagnostic.col,
        },
        "source": {
            "line": diagnostic.snippet,
            "caret_column": diagnostic.caret_col,
            "caret_length": diagnostic.caret_len,
        },
        "hints": diagnostic.hints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_is_isolated_per_command_thread() {
        let spawn = |selected| {
            std::thread::spawn(move || {
                set_format(selected);
                std::thread::yield_now();
                format()
            })
        };
        let text = spawn(DiagnosticFormat::Text);
        let json = spawn(DiagnosticFormat::Json);

        assert_eq!(text.join().unwrap(), DiagnosticFormat::Text);
        assert_eq!(json.join().unwrap(), DiagnosticFormat::Json);
        assert_eq!(format(), DiagnosticFormat::Text);
    }
}
