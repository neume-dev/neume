//! `neume gui <FILE> <TRACK>`: boot the live runtime, open the native
//! plugin GUI for one named track, and park until the user closes the
//! window or sends SIGINT.
//!
//! Threading: parking the process main thread on the platform window
//! manager is mandatory (AppKit asserts on `NSApplication` access from
//! other threads). [`neume_rt::run_main_thread`] takes ownership of
//! the calling thread, spawns a worker that does the rest of the load
//! / runtime setup, and returns the worker's result when the worker
//! function exits.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use clap::Args;
use neume_dsl::lifecycle::HookPhase;
use neume_live::{
    LaunchQuantize, LiveRuntime, RuntimeOptions,
    live_plugins::from_program as live_plugins_from_program,
};
use neume_rt::plugin_window::{
    WindowManagerErrorDisposition, WindowManagerEvent, WindowRequestDisposition, WindowRequestKind,
};
use neume_rt::{WindowManagerHandle, run_main_thread};
use serde_json::{Value, json};

use crate::{CliError, DiagnosticEmitter, DiagnosticFormat};

/// Arguments for `neume gui`.
#[derive(Args, Debug)]
pub struct GuiArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Name (or 0-based index) of the track whose plugin GUI to open.
    pub track: String,
    /// Explicit audio profile used by the live plugin host.
    #[arg(long = "audio-profile", value_name = "PATH")]
    pub audio_profile: PathBuf,
}

/// Dispatch entry point.
pub fn run(args: &GuiArgs) -> Result<(), CliError> {
    // Clone into owned values so the worker closure is `'static`.
    let file = args.file.clone();
    let track = args.track.clone();
    let audio_profile = args.audio_profile.clone();
    let diagnostic_format = crate::diagnostic::format();
    run_main_thread(move |handle| {
        install_worker_diagnostic_format(diagnostic_format);
        worker(handle, &file, &track, &audio_profile)
    })
}

fn install_worker_diagnostic_format(format: DiagnosticFormat) {
    crate::diagnostic::set_format(format);
}

fn worker(
    handle: WindowManagerHandle,
    file: &Path,
    track: &str,
    audio_profile_path: &Path,
) -> Result<(), CliError> {
    let window_events = handle.clone();
    let loaded = crate::source::load_program(file)?;
    let program = loaded.program;
    let session_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_owned();
    let mut session =
        crate::source::session_from_program(&program, &session_name).map_err(|e| match e {
            neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
            other => CliError::FromProgram(other.to_string()),
        })?;
    let track_idx = resolve_track(&session, track)?;
    let hooks = crate::source::stage_hooks(
        &program,
        &loaded.source,
        &loaded.path,
        &[HookPhase::Compile, HookPhase::Load],
    )?;
    let plugins = live_plugins_from_program(&program, &mut session);
    let options = RuntimeOptions {
        auto_start_arrangement: !session.arrangement.is_empty(),
        audio_profile: Some(crate::load_explicit_audio_profile(audio_profile_path)?),
        ..RuntimeOptions::default()
    };
    let runtime = LiveRuntime::start_with_plugins_and_windows(session, plugins, &options, handle)
        .map_err(|e| CliError::Runtime(e.to_string()))?;
    crate::source::emit_hooks(hooks);
    crate::runtime_projection::drain(&runtime);

    DiagnosticEmitter::current().status_with_details(
        "gui_open",
        format!(
            "neume gui: audio at {} Hz, opening plugin GUI on track `{track}` (#{track_idx})",
            runtime.sample_rate(),
        ),
        &json!({
            "sample_rate_hz": runtime.sample_rate(),
            "track": track,
            "track_index": track_idx,
        }),
    );
    runtime.set_launch_quantize(LaunchQuantize::None);
    runtime.open_plugin_gui(track_idx);

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_handler = stop_flag.clone();
    ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    })
    .map_err(|e| CliError::Io(std::io::Error::other(format!("ctrl-c handler: {e}"))))?;

    DiagnosticEmitter::current().status("operator_instruction", "neume gui: press Ctrl-C to close");
    while !stop_flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
        drain_window_manager_events(&window_events);
        crate::runtime_projection::drain(&runtime);
    }
    DiagnosticEmitter::current().status("gui_close", "neume gui: closing...");
    runtime.close_plugin_gui(track_idx);
    std::thread::sleep(Duration::from_millis(150));
    drain_window_manager_events(&window_events);
    crate::runtime_projection::drain(&runtime);
    runtime.shutdown();
    Ok(())
}

fn drain_window_manager_events(handle: &WindowManagerHandle) {
    while let Some(event) = handle.try_next_event() {
        project_window_manager_event(event).emit();
    }
}

#[derive(Debug)]
struct WindowManagerProjection {
    warning: bool,
    kind: &'static str,
    message: String,
    details: Value,
}

impl WindowManagerProjection {
    fn emit(self) {
        let emitter = DiagnosticEmitter::current();
        if self.warning {
            emitter.warning_with_details(self.kind, self.message, &self.details);
        } else {
            emitter.status_with_details(self.kind, self.message, &self.details);
        }
    }
}

fn project_window_manager_event(event: WindowManagerEvent) -> WindowManagerProjection {
    match event {
        WindowManagerEvent::Outcome {
            id,
            request,
            disposition,
        } => {
            let request = window_request_name(request);
            let (disposition, error, warning) = match disposition {
                WindowRequestDisposition::Succeeded => ("succeeded", None, false),
                WindowRequestDisposition::IgnoredUnknownWindow => {
                    ("ignored_unknown_window", None, true)
                }
                WindowRequestDisposition::Failed(error) => {
                    ("failed", Some(window_error_name(error)), true)
                }
            };
            WindowManagerProjection {
                warning,
                kind: "window_manager_outcome",
                message: format!(
                    "neume gui: window_manager id={} request={request} disposition={disposition} error={}",
                    id.0,
                    error.unwrap_or("none")
                ),
                details: json!({
                    "window_id": id.0,
                    "request": request,
                    "disposition": disposition,
                    "error": error,
                }),
            }
        }
        WindowManagerEvent::Overflow { dropped } => WindowManagerProjection {
            warning: true,
            kind: "window_manager_overflow",
            message: format!(
                "neume gui: window_manager disposition=overflow events_dropped={dropped}"
            ),
            details: json!({
                "disposition": "overflow",
                "events_dropped": dropped,
            }),
        },
    }
}

const fn window_request_name(request: WindowRequestKind) -> &'static str {
    match request {
        WindowRequestKind::OpenForHost => "open_for_host",
        WindowRequestKind::Close => "close",
    }
}

const fn window_error_name(error: WindowManagerErrorDisposition) -> &'static str {
    match error {
        WindowManagerErrorDisposition::AttachRejected => "attach_rejected",
        WindowManagerErrorDisposition::DetachRejected => "detach_rejected",
        WindowManagerErrorDisposition::PlatformUnsupported => "platform_unsupported",
    }
}

fn resolve_track(session: &neume_live::Session, token: &str) -> Result<usize, CliError> {
    if let Ok(idx) = token.parse::<usize>() {
        if idx < session.tracks.len() {
            return Ok(idx);
        }
        return Err(CliError::UnknownVoice {
            name: format!("index {idx} out of range ({} tracks)", session.tracks.len()),
        });
    }
    session
        .tracks
        .iter()
        .position(|t| t.name == token)
        .ok_or_else(|| CliError::UnknownVoice {
            name: token.to_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_worker_inherits_json_format_and_renders_one_json_line() {
        let previous = crate::diagnostic::format();
        crate::diagnostic::set_format(DiagnosticFormat::Json);
        let selected = crate::diagnostic::format();
        crate::diagnostic::set_format(previous);

        let line = std::thread::spawn(move || {
            assert_eq!(crate::diagnostic::format(), DiagnosticFormat::Text);
            install_worker_diagnostic_format(selected);
            DiagnosticEmitter::current()
                .status_line_for_test("gui_open", "neume gui: opening fixture")
        })
        .join()
        .unwrap();

        let text = String::from_utf8(line).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with('\n'));
        let record: serde_json::Value = serde_json::from_str(text.trim_end()).unwrap();
        assert_eq!(record["record"], "status");
        assert_eq!(record["kind"], "gui_open");
        assert_eq!(record["message"], "neume gui: opening fixture");
    }

    #[test]
    fn window_outcomes_retain_exact_identity_request_and_failure() {
        let projection = project_window_manager_event(WindowManagerEvent::Outcome {
            id: neume_rt::WindowId(42),
            request: WindowRequestKind::OpenForHost,
            disposition: WindowRequestDisposition::Failed(
                WindowManagerErrorDisposition::AttachRejected,
            ),
        });

        assert!(projection.warning);
        assert_eq!(projection.details["window_id"], 42);
        assert_eq!(projection.details["request"], "open_for_host");
        assert_eq!(projection.details["disposition"], "failed");
        assert_eq!(projection.details["error"], "attach_rejected");
    }

    #[test]
    fn window_overflow_is_visible_with_its_exact_bound_loss() {
        let projection = project_window_manager_event(WindowManagerEvent::Overflow { dropped: 17 });

        assert!(projection.warning);
        assert_eq!(projection.kind, "window_manager_overflow");
        assert_eq!(projection.details["events_dropped"], 17);
        assert!(projection.message.contains("events_dropped=17"));
    }
}
