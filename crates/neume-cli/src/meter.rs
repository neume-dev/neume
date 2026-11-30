//! `neume meter`: offline LUFS / true-peak analysis of a stereo WAV
//! file, or one-line realtime meter readouts streamed to stderr during
//! a live session.
//!
//! Offline mode reads the file end-to-end through a
//! [`neume_dsp::LoudnessMeter`] and prints integrated LUFS, true-peak
//! (L/R, dBTP), short-term LUFS, and a delivery-target summary for the
//! common broadcast targets (EBU R128, streaming -14 LUFS, ATSC A/85,
//! and -16 LUFS podcast).

use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::Args;

use crate::CliError;

/// Arguments for `neume meter`.
#[derive(Args, Debug)]
pub struct MeterArgs {
    /// Read a stereo WAV file end-to-end and print its EBU R128
    /// integrated LUFS, true-peak (dBTP), and the broadcast delivery
    /// summary. Mutually exclusive with `--realtime` and `--analyze`.
    #[arg(long = "master", value_name = "WAV_PATH", conflicts_with_all = ["realtime", "analyze"])]
    pub master: Option<PathBuf>,
    /// Run a live session (loading the given `.neu` file or audio
    /// device) and emit one meter line every 100 ms to stderr. Mutually
    /// exclusive with `--master`.
    #[arg(long = "realtime", conflicts_with = "analyze")]
    pub realtime: bool,
    /// Explicit audio profile for `--realtime` physical streams.
    #[arg(long = "audio-profile", value_name = "PATH", requires = "realtime")]
    pub audio_profile: Option<PathBuf>,
    /// Render the given `.neu` file offline and print per-track LUFS,
    /// short-term loudness, and true-peak for every voice / bus / send
    /// in the session. Mutually exclusive with `--master` and
    /// `--realtime`. Mix-balance tool: lets you see which buses are
    /// dominating the master before reaching for the gain knob.
    #[arg(long = "analyze", value_name = "FILE")]
    pub analyze: Option<PathBuf>,
    /// Render duration in seconds for `--analyze`. Defaults to the
    /// arrangement's total bar length at the file's BPM, or 32 s if
    /// the file declares no arrangement.
    #[arg(long = "seconds")]
    pub analyze_seconds: Option<f32>,
    /// Emit `--analyze` results as machine-readable JSON.
    #[arg(long = "json")]
    pub json: bool,
    /// `.neu` source file used by `--realtime` mode.
    #[arg(value_name = "FILE")]
    pub file: Option<PathBuf>,
}

/// Dispatch.
pub fn run(args: &MeterArgs) -> Result<(), CliError> {
    run_with_output(args, false, false)
}

/// Dispatch with global progress-output controls.
pub fn run_with_output(args: &MeterArgs, quiet: bool, verbose: bool) -> Result<(), CliError> {
    // clap `conflicts_with`/`conflicts_with_all` on the three mode
    // flags rejects any combination before dispatch reaches here.
    if let Some(path) = &args.master {
        return run_master(path);
    }
    if let Some(path) = &args.analyze {
        return run_analyze(path, args.analyze_seconds, args.json, quiet, verbose);
    }
    if args.realtime {
        return run_realtime(args);
    }
    Err(CliError::Usage(
        "specify --master <wav>, --realtime, or --analyze <neu>".to_owned(),
    ))
}

/// Offline render a `.neu` file and print per-track loudness. Useful
/// for diagnosing which bus is dominating the mix.
fn run_analyze(
    path: &Path,
    user_seconds: Option<f32>,
    json: bool,
    quiet: bool,
    verbose: bool,
) -> Result<(), CliError> {
    const SAMPLE_RATE: u32 = 48_000;
    const FRAMES_PER_BLOCK: u32 = 512;

    let program = crate::source::load_program(path)?.program;
    let mut session = crate::source::session_from_program(&program, "analyze")
        .map_err(|err| CliError::Runtime(err.to_string()))?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);

    // Compute render length from the arrangement or fall back to 32 s.
    let bpm = neume_standard::schedule(&program).map_or(120.0, |schedule| schedule.bpm);
    let seconds = if let Some(s) = user_seconds {
        s.max(0.1)
    } else if !session.arrangement.is_empty() {
        let bars = session
            .arrangement
            .iter()
            .map(|s| s.end_bar)
            .max()
            .unwrap_or(0);
        (f64::from(bars) * 4.0 * 60.0 / bpm) as f32 + 1.0
    } else {
        32.0
    };
    let total_frames = (f64::from(seconds) * f64::from(SAMPLE_RATE)).ceil() as u64;

    if !json {
        println!(
            "analyzing {} ({:.2} s @ {} Hz, {} tracks)",
            path.display(),
            seconds,
            SAMPLE_RATE,
            session.tracks.len(),
        );
    }

    let options = neume_live::RuntimeOptions {
        initial_bpm: bpm,
        auto_start_arrangement: true,
        ..neume_live::RuntimeOptions::default()
    };
    let mut progress = crate::progress::ProgressReporter::new(
        "neume meter: analyzing",
        quiet,
        verbose,
        SAMPLE_RATE,
    );
    let (samples, stats) = neume_live::runtime::render_offline_with_stats_and_progress(
        session,
        plugins,
        &options,
        SAMPLE_RATE,
        FRAMES_PER_BLOCK,
        total_frames,
        &mut |done, total| progress.update(done, total),
    )
    .map_err(|err| CliError::Runtime(err.to_string()))?;

    // Master loudness from the rendered samples.
    let mut master_meter = neume_dsp::LoudnessMeter::new(SAMPLE_RATE as f32);
    master_meter.push(&samples);
    let master_int = master_meter.integrated_lufs();
    let master_st = master_meter.short_term_lufs();
    let master_tp_l = master_meter.true_peak_l_db();
    let master_tp_r = master_meter.true_peak_r_db();

    let mut entries: Vec<&neume_live::runtime::TrackStats> = stats.iter().collect();
    // Sort by integrated LUFS descending (loudest first) so both the
    // human and machine-readable views have one stable ordering.
    entries.sort_by(|a, b| {
        b.integrated_lufs
            .partial_cmp(&a.integrated_lufs)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if json {
        println!(
            "{}",
            render_analysis_json(
                seconds,
                SAMPLE_RATE,
                [master_int, master_st, master_tp_l, master_tp_r],
                &entries,
            )?
        );
        return Ok(());
    }

    println!();
    println!("master");
    println!("  integrated LUFS  : {master_int:7.2}");
    println!("  short-term LUFS  : {master_st:7.2}");
    println!("  true peak L      : {master_tp_l:7.2} dBTP");
    println!("  true peak R      : {master_tp_r:7.2} dBTP");
    println!();
    println!("per-track loudness (relative to master shown in column 1)");
    println!(
        "  {:<24} {:>5}  {:>9}  {:>9}  {:>9}  {:>9}",
        "track", "kind", "int LUFS", "short LUFS", "TP L dBTP", "TP R dBTP"
    );
    println!("  {}", "-".repeat(78));
    for s in entries {
        let int_str = if s.integrated_lufs.is_finite() {
            format!("{:7.2}", s.integrated_lufs)
        } else {
            "  -inf".to_owned()
        };
        let st_str = if s.short_term_lufs.is_finite() {
            format!("{:7.2}", s.short_term_lufs)
        } else {
            "  -inf".to_owned()
        };
        println!(
            "  {:<24} {:>5}  {:>9}  {:>9}  {:>9.2}  {:>9.2}",
            truncate(&s.name, 24),
            short_kind(&s.kind),
            int_str,
            st_str,
            s.true_peak_l_db,
            s.true_peak_r_db,
        );
    }
    println!();
    println!("interpretation:");
    println!("  - integrated LUFS is the gated EBU R128 average across the full render.");
    println!("  - relative differences are the mix levels: a track 12 dB below the master");
    println!("    sits at -12 LU which for microhouse is roughly the pad target.");
    println!("  - tracks at -inf produced no audible signal during the render.");
    Ok(())
}

fn render_analysis_json(
    seconds: f32,
    sample_rate: u32,
    master: [f32; 4],
    tracks: &[&neume_live::runtime::TrackStats],
) -> Result<String, CliError> {
    let tracks: Vec<_> = tracks
        .iter()
        .map(|track| {
            serde_json::json!({
                "name": track.name.as_str(),
                "kind": track.kind.as_str(),
                "integrated_lufs": finite_lufs(track.integrated_lufs),
                "short_term_lufs": finite_lufs(track.short_term_lufs),
                "true_peak_l_db": track.true_peak_l_db,
                "true_peak_r_db": track.true_peak_r_db,
            })
        })
        .collect();
    let value = serde_json::json!({
        "seconds": seconds,
        "sample_rate": sample_rate,
        "master": {
            "integrated_lufs": finite_lufs(master[0]),
            "short_term_lufs": finite_lufs(master[1]),
            "true_peak_l_db": master[2],
            "true_peak_r_db": master[3],
        },
        "tracks": tracks,
    });
    Ok(serde_json::to_string_pretty(&value)?)
}

fn finite_lufs(value: f32) -> Option<f32> {
    value.is_finite().then_some(value)
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_owned()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

fn short_kind(s: &str) -> &str {
    match s {
        "Midi" => "midi",
        "Audio" => "audio",
        "Send" => "send",
        "Master" => "mst",
        other => other,
    }
}

fn run_master(path: &Path) -> Result<(), CliError> {
    let mut reader = hound::WavReader::open(path).map_err(|e| io_from_hound(&e))?;
    let spec = reader.spec();
    if spec.channels != 1 && spec.channels != 2 {
        return Err(CliError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("unsupported channel count: {}", spec.channels),
        )));
    }
    let sr = spec.sample_rate as f32;
    let mut meter = neume_dsp::LoudnessMeter::new(sr);
    let mut stereo = Vec::<f32>::with_capacity(4096);
    match spec.sample_format {
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample;
            let scale = 1.0 / (1u32 << (bits - 1)) as f32;
            for sample in reader.samples::<i32>() {
                let s = sample.map_err(|e| io_from_hound(&e))? as f32 * scale;
                push_sample(&mut stereo, s, spec.channels, &mut meter);
            }
        }
        hound::SampleFormat::Float => {
            for sample in reader.samples::<f32>() {
                let s = sample.map_err(|e| io_from_hound(&e))?;
                push_sample(&mut stereo, s, spec.channels, &mut meter);
            }
        }
    }
    if !stereo.is_empty() {
        meter.push(&stereo);
    }
    let integrated = meter.integrated_lufs();
    let momentary = meter.momentary_lufs();
    let short_term = meter.short_term_lufs();
    let tp_l = meter.true_peak_l_db();
    let tp_r = meter.true_peak_r_db();
    println!("{}", path.display());
    println!("  sample rate        : {} Hz", spec.sample_rate);
    println!("  channels           : {}", spec.channels);
    println!("  integrated loudness: {integrated:7.2} LUFS");
    println!("  short-term loudness: {short_term:7.2} LUFS");
    println!("  momentary loudness : {momentary:7.2} LUFS");
    println!("  true peak L        : {tp_l:7.2} dBTP");
    println!("  true peak R        : {tp_r:7.2} dBTP");
    println!();
    println!("  broadcast deliveries");
    println!(
        "    EBU R128         (-23 LUFS, -1 dBTP)  : {}",
        delivery(integrated, tp_l.max(tp_r), -23.0, -1.0)
    );
    println!(
        "    streaming        (-14 LUFS, -1 dBTP)  : {}",
        delivery(integrated, tp_l.max(tp_r), -14.0, -1.0)
    );
    println!(
        "    ATSC A/85        (-24 LUFS, -2 dBTP)  : {}",
        delivery(integrated, tp_l.max(tp_r), -24.0, -2.0)
    );
    println!(
        "    podcast          (-16 LUFS, -1 dBTP)  : {}",
        delivery(integrated, tp_l.max(tp_r), -16.0, -1.0)
    );
    Ok(())
}

fn push_sample(buf: &mut Vec<f32>, s: f32, channels: u16, meter: &mut neume_dsp::LoudnessMeter) {
    if channels == 1 {
        buf.push(s);
        buf.push(s);
    } else {
        buf.push(s);
    }
    if buf.len() >= 8192 && buf.len().is_multiple_of(2) {
        meter.push(buf);
        buf.clear();
    }
}

fn delivery(integrated: f32, max_tp: f32, target_lufs: f32, target_tp: f32) -> String {
    let delta = integrated - target_lufs;
    let tp_over = max_tp - target_tp;
    let lufs_word = if delta.abs() < 0.5 {
        "on target"
    } else if delta > 0.0 {
        "too loud"
    } else {
        "too quiet"
    };
    let tp_word = if tp_over > 0.0 {
        format!("true-peak {tp_over:+.2} dB over ceiling")
    } else {
        "true-peak within ceiling".to_owned()
    };
    format!("{delta:+.2} LU ({lufs_word}), {tp_word}")
}

fn run_realtime(args: &MeterArgs) -> Result<(), CliError> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = Arc::new(AtomicBool::new(false));
    let stop_handler = stop.clone();
    let _ = ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    });

    let Some(path) = &args.file else {
        return Err(CliError::Usage(
            "--realtime requires a `.neu` source file".to_owned(),
        ));
    };
    let audio_profile_path = args
        .audio_profile
        .as_ref()
        .ok_or_else(|| CliError::Usage("--realtime requires --audio-profile PATH".to_owned()))?;
    let audio_profile = crate::load_explicit_audio_profile(audio_profile_path)?;
    let program = crate::source::load_program(path)?.program;
    let mut session = crate::source::session_from_program(&program, "meter")
        .map_err(|err| CliError::Runtime(err.to_string()))?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);
    let runtime = neume_live::LiveRuntime::start_with_plugins(
        session,
        plugins,
        &neume_live::RuntimeOptions {
            initial_bpm: 0.0,
            audio_profile: Some(audio_profile),
            ..neume_live::RuntimeOptions::default()
        },
    )
    .map_err(|err| CliError::Runtime(err.to_string()))?;
    runtime.play();
    let tick = Duration::from_millis(100);
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(tick);
        let s = runtime.snapshot();
        crate::DiagnosticEmitter::current().status(
            "realtime_meter",
            format!(
                "M {:>6.2} LUFS  S {:>6.2}  I {:>6.2}  TP L {:>6.2}  R {:>6.2} dBTP",
                s.master_lufs_momentary,
                s.master_lufs_short_term,
                s.master_lufs_integrated,
                s.master_true_peak_l,
                s.master_true_peak_r,
            ),
        );
    }
    runtime.stop();
    Ok(())
}

fn io_from_hound(err: &hound::Error) -> CliError {
    CliError::Io(std::io::Error::other(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(path: &std::path::Path, sr: u32, samples: &[f32]) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn master_reads_sine_wav_and_reports_finite_lufs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sine.wav");
        let sr = 48_000_u32;
        let mut buf = Vec::with_capacity((sr as usize) * 2 * 4);
        for i in 0..sr as usize * 4 {
            let s = 0.25 * ((std::f32::consts::TAU * 997.0 * (i as f32) / sr as f32).sin());
            buf.push(s);
            buf.push(s);
        }
        write_wav(&path, sr, &buf);
        let args = MeterArgs {
            master: Some(path),
            realtime: false,
            audio_profile: None,
            file: None,
            analyze: None,
            analyze_seconds: None,
            json: false,
        };
        run(&args).unwrap();
    }

    #[test]
    fn analysis_json_has_stable_master_and_track_shapes() {
        let track = neume_live::runtime::TrackStats {
            name: "silent".to_owned(),
            kind: "Midi".to_owned(),
            integrated_lufs: f32::NEG_INFINITY,
            short_term_lufs: -22.0,
            true_peak_l_db: -4.0,
            true_peak_r_db: -5.0,
        };
        let text =
            render_analysis_json(4.0, 48_000, [-14.0, -16.0, -1.0, -1.5], &[&track]).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(value["master"].is_object());
        assert!(value["tracks"].is_array());
        assert!(value["tracks"][0]["integrated_lufs"].is_null());
        assert_eq!(value["tracks"][0]["kind"], "Midi");
    }

    #[test]
    fn analysis_json_encodes_non_finite_master_lufs_as_null() {
        let json =
            render_analysis_json(1.0, 48_000, [f32::NEG_INFINITY, f32::NAN, -1.0, -2.0], &[])
                .unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value["master"]["integrated_lufs"].is_null());
        assert!(value["master"]["short_term_lufs"].is_null());
    }
}
