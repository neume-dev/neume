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
use neume_live::{
    LaunchQuantize, LiveRuntime, RuntimeOptions,
    live_plugins::from_program as live_plugins_from_program,
};
use neume_rt::{WindowManagerHandle, run_main_thread};

use crate::CliError;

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
    run_main_thread(move |handle| worker(handle, &file, &track, &audio_profile))
}

fn worker(
    handle: WindowManagerHandle,
    file: &Path,
    track: &str,
    audio_profile_path: &Path,
) -> Result<(), CliError> {
    let program = crate::source::load_program(file)?.program;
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
    let plugins = live_plugins_from_program(&program, &mut session);
    let options = RuntimeOptions {
        auto_start_arrangement: !session.arrangement.is_empty(),
        audio_profile: Some(crate::load_explicit_audio_profile(audio_profile_path)?),
        ..RuntimeOptions::default()
    };
    let runtime = LiveRuntime::start_with_plugins_and_windows(session, plugins, &options, handle)
        .map_err(|e| CliError::Runtime(e.to_string()))?;

    println!(
        "neume gui: audio at {} Hz, opening plugin GUI on track `{track}` (#{track_idx})",
        runtime.sample_rate(),
    );
    if !runtime.plugin_gui_is_open(track_idx) {
        // The runtime may surface a diagnostic via eprintln! when the
        // host has no GUI yet; the empty NSWindow still appears so the
        // user can confirm the main-thread loop is alive.
        println!(
            "neume gui: track {track_idx} has no plugin instrument yet --- requesting a parent window anyway",
        );
    }
    runtime.set_launch_quantize(LaunchQuantize::None);
    runtime.open_plugin_gui(track_idx);

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_handler = stop_flag.clone();
    ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    })
    .map_err(|e| CliError::Io(std::io::Error::other(format!("ctrl-c handler: {e}"))))?;

    println!("neume gui: press Ctrl-C to close");
    while !stop_flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("\nneume gui: closing...");
    runtime.close_plugin_gui(track_idx);
    std::thread::sleep(Duration::from_millis(150));
    runtime.shutdown();
    Ok(())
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
