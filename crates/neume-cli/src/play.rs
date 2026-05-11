//! `neume play <file.neu>`: load a DSL program, start the live
//! runtime, and block on Ctrl-C.
//!
//! This is the fastest way for a user to hear their composition:
//! no MIDI setup required, the built-in synth handles every voice.
//! External MIDI ports declared with `bus name : midi 'PORT'` are
//! auto-opened so a mixed-routing session works the same way.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use clap::Args;
use cpal::traits::{DeviceTrait, HostTrait};
use neume_live::{LaunchQuantize, LiveRuntime, RuntimeOptions, from_program};

use crate::CliError;

/// Arguments for `neume play`.
#[derive(Args, Debug)]
pub struct PlayArgs {
    /// Path to a `.neu` source file.
    pub file: Option<PathBuf>,
    /// Additional external MIDI port substrings to open
    /// (case-insensitive). May be repeated.
    #[arg(long = "midi", value_name = "SUBSTRING")]
    pub midi_ports: Vec<String>,
    /// Override the BPM (otherwise `@bpm` from the file is used).
    #[arg(long, value_name = "BPM")]
    pub bpm: Option<f64>,
    /// List available cpal output devices and exit.
    #[arg(long = "list-devices")]
    pub list_devices: bool,
    /// Disable the built-in synth (use external MIDI only).
    #[arg(long)]
    pub no_synth: bool,
    /// Scene index to launch on start (default 0). Pass `-1` to skip
    /// auto-launching and only fire clips via explicit launch commands.
    #[arg(long, value_name = "INDEX", default_value_t = 0_i32)]
    pub scene: i32,
}

/// Dispatch entry point.
pub fn run(args: &PlayArgs) -> Result<(), CliError> {
    if args.list_devices {
        list_devices();
        return Ok(());
    }
    let file = args.file.as_ref().ok_or_else(|| {
        CliError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "missing <FILE>: pass a .neu source file or use --list-devices",
        ))
    })?;

    let source = std::fs::read_to_string(file)?;
    let program = neume_dsl::parse(&source).map_err(|_| CliError::ParseFailure)?;
    let session_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_owned();
    let session = from_program(&program, &session_name).map_err(|e| match e {
        neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
    })?;

    let file_bpm = neume_dsl::schedule(&program).map_or(0.0, |s| s.bpm);
    let options = RuntimeOptions {
        external_midi_ports: args.midi_ports.clone(),
        enable_builtin_synth: !args.no_synth,
        initial_bpm: args.bpm.unwrap_or(file_bpm),
    };
    let runtime = LiveRuntime::start(session, &options).map_err(|e| map_runtime_err(&e))?;

    println!(
        "neume play: device sample rate {} Hz, {} channels, built-in synth {}",
        runtime.sample_rate(),
        runtime.channels(),
        if args.no_synth { "off" } else { "on" }
    );
    let ports = runtime.external_midi_ports();
    if ports.is_empty() {
        println!("neume play: external MIDI ports: (none)");
    } else {
        println!("neume play: external MIDI ports: {}", ports.join(", "));
    }
    println!("neume play: press Ctrl-C to stop");

    // Switch to no-quantize so the auto-launched scene fires
    // immediately rather than waiting for the next bar boundary; an
    // audition CLI should produce sound on the first tick.
    runtime.set_launch_quantize(LaunchQuantize::None);
    runtime.play();
    if args.scene >= 0 {
        runtime.launch_scene(args.scene as usize);
        println!("neume play: launched scene {}", args.scene);
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_handler = stop_flag.clone();
    ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    })
    .map_err(|e| CliError::Io(std::io::Error::other(format!("ctrl-c handler: {e}"))))?;

    let mut last_block_count = 0_usize;
    while !stop_flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(250));
        let snap = runtime.snapshot();
        if snap.block_count != last_block_count {
            last_block_count = snap.block_count;
            println!(
                "  tick {:>8} | bpm {:>6.2} | voices {:>2} | peak L {:.2} R {:.2}",
                snap.transport_tick, snap.bpm, snap.voice_count, snap.peak_l, snap.peak_r,
            );
        }
    }

    println!("\nneume play: stopping...");
    runtime.stop();
    std::thread::sleep(Duration::from_millis(150));
    runtime.shutdown();
    Ok(())
}

fn list_devices() {
    let host = cpal::default_host();
    println!("default host: {}", host.id().name());
    if let Some(default) = host.default_output_device() {
        let name = default
            .description()
            .map_or_else(|_| "<unnamed>".to_owned(), |d| d.to_string());
        println!("default output: {name}");
    } else {
        println!("default output: (none)");
    }
    println!("\navailable output devices:");
    match host.output_devices() {
        Ok(devices) => {
            for d in devices {
                match d.description() {
                    Ok(n) => println!("  - {n}"),
                    Err(e) => println!("  - <error: {e}>"),
                }
            }
        }
        Err(e) => println!("  <error listing devices: {e}>"),
    }
}

fn map_runtime_err(err: &neume_live::RuntimeError) -> CliError {
    CliError::Io(std::io::Error::other(err.to_string()))
}
