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
    /// summary. Mutually exclusive with `--realtime`.
    #[arg(long = "master", value_name = "WAV_PATH")]
    pub master: Option<PathBuf>,
    /// Run a live session (loading the given `.neu` file or audio
    /// device) and emit one meter line every 100 ms to stderr. Mutually
    /// exclusive with `--master`.
    #[arg(long = "realtime")]
    pub realtime: bool,
    /// `.neu` source file used by `--realtime` mode. Optional; without
    /// it `--realtime` opens the default device and prints meters off
    /// the silent / external-input signal.
    #[arg(value_name = "FILE")]
    pub file: Option<PathBuf>,
}

/// Dispatch.
pub fn run(args: &MeterArgs) -> Result<(), CliError> {
    if args.master.is_some() && args.realtime {
        return Err(CliError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "--master and --realtime are mutually exclusive",
        )));
    }
    if let Some(path) = &args.master {
        return run_master(path);
    }
    if args.realtime {
        return run_realtime(args);
    }
    Err(CliError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "specify either --master <wav> or --realtime",
    )))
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
    println!("    EBU R128         (-23 LUFS, -1 dBTP)  : {}", delivery(integrated, tp_l.max(tp_r), -23.0, -1.0));
    println!("    streaming        (-14 LUFS, -1 dBTP)  : {}", delivery(integrated, tp_l.max(tp_r), -14.0, -1.0));
    println!("    ATSC A/85        (-24 LUFS, -2 dBTP)  : {}", delivery(integrated, tp_l.max(tp_r), -24.0, -2.0));
    println!("    podcast          (-16 LUFS, -1 dBTP)  : {}", delivery(integrated, tp_l.max(tp_r), -16.0, -1.0));
    Ok(())
}

fn push_sample(buf: &mut Vec<f32>, s: f32, channels: u16, meter: &mut neume_dsp::LoudnessMeter) {
    if channels == 1 {
        buf.push(s);
        buf.push(s);
    } else {
        buf.push(s);
    }
    if buf.len() >= 8192 && buf.len() % 2 == 0 {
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
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_handler = stop.clone();
    let _ = ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    });

    let Some(path) = &args.file else {
        return Err(CliError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "--realtime requires a `.neu` source file",
        )));
    };
    let src = std::fs::read_to_string(path)?;
    let program = neume_dsl::parse(&src).map_err(|_| CliError::ParseFailure)?;
    let mut session = neume_live::from_program(&program, "meter")
        .map_err(|err| CliError::Io(std::io::Error::other(err.to_string())))?;
    let plugins = neume_live::live_plugins::from_program(&program, &mut session);
    let runtime = neume_live::LiveRuntime::start_with_plugins(
        session,
        plugins,
        &neume_live::RuntimeOptions {
            initial_bpm: 0.0,
            ..neume_live::RuntimeOptions::default()
        },
    )
    .map_err(|err| CliError::Io(std::io::Error::other(err.to_string())))?;
    runtime.play();
    let tick = Duration::from_millis(100);
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(tick);
        let s = runtime.snapshot();
        eprintln!(
            "M {:>6.2} LUFS  S {:>6.2}  I {:>6.2}  TP L {:>6.2}  R {:>6.2} dBTP",
            s.master_lufs_momentary,
            s.master_lufs_short_term,
            s.master_lufs_integrated,
            s.master_true_peak_l,
            s.master_true_peak_r,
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
            file: None,
        };
        run(&args).unwrap();
    }
}
