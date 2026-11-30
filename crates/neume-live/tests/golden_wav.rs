//! Golden-WAV regression suite.
//!
//! Each fixture is a `.neu` source under `examples/golden/`. The
//! harness runs the fixture through [`neume_live::runtime::render_offline`]
//! at a fixed sample rate, block size, and duration, then asserts the
//! interleaved stereo output against a checked-in reference WAV.
//!
//! Set `WRITE_GOLDEN=1` when invoking `cargo test` to regenerate the
//! goldens in-place instead of comparing against them. This is the
//! standard golden-file regen workflow: review the diff in
//! `git status`, commit the new bytes if (and only if) the audio
//! change is intentional.
//!
//! Tolerances default to RMS +/- 0.5 dB and master peak +/- 0.3 dB.
//! These are tight enough to surface routing / mixer / synth-path
//! regressions but loose enough to absorb harmless floating-point
//! drift between platforms. The render itself is bit-exact deterministic
//! per the offline path; if a fixture fails its own freshly regenerated
//! golden, the source of non-determinism is the synth or LFO and must
//! be fixed there.

use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use neume_live::live_plugins::from_program as live_plugins_from_program;
use neume_live::{LivePlugins, RuntimeOptions, Session};

/// Sample rate every golden render uses.
const SAMPLE_RATE: u32 = 48_000;
/// Block size every golden render uses; matches the CLI default so
/// the goldens reproduce a realistic block boundary.
const FRAMES_PER_BLOCK: u32 = 512;

/// Default tolerances. Chosen empirically: RMS dB tracks the bulk
/// energy of the render, peak tracks the loudest transient. Both are
/// expressed in dB so they're scale-invariant relative to the golden.
const DEFAULT_RMS_TOL_DB: f32 = 0.5;
const DEFAULT_PEAK_TOL_DB: f32 = 0.3;

/// Resolve the absolute path of a fixture under `examples/golden/`.
/// The integration test binary's `CARGO_MANIFEST_DIR` points at
/// `crates/neume-live/`, so we hop up two levels to reach the repo
/// root.
fn fixture_path(fixture: &str) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.pop(); // crates/
    p.pop(); // repo root
    p.push("examples");
    p.push("golden");
    p.push(fixture);
    p
}

/// Render the named `.neu` fixture for `total_seconds` of audio.
/// Returns the interleaved stereo `f32` buffer the offline renderer
/// produced. Panics on any failure (this is test code; failures are
/// programmer errors in the fixture or runtime).
fn render_fixture(fixture: &str, total_seconds: f64) -> Vec<f32> {
    let neu_path = fixture_path(fixture);
    let source = std::fs::read_to_string(&neu_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", neu_path.display()));
    let program =
        neume_dsl::parse(&source).unwrap_or_else(|e| panic!("parse {}: {e:?}", neu_path.display()));
    let stem = neu_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fixture")
        .to_owned();
    let mut session: Session = neume_live::from_program(&program, &stem)
        .unwrap_or_else(|e| panic!("from_program {fixture}: {e}"));
    let plugins: LivePlugins = live_plugins_from_program(&program, &mut session);

    let sched = neume_dsl::schedule(&program).ok();
    let initial_bpm = sched.as_ref().map_or(0.0, |s| s.bpm);
    let has_arrangement = !session.arrangement.is_empty();

    let options = RuntimeOptions {
        external_midi_ports: Vec::new(),
        enable_builtin_synth: true,
        initial_bpm,
        auto_start_arrangement: has_arrangement,
        loop_arrangement: false,
        audio_profile: None,
        audio_overrides: neume_rt::AudioInvocationOverrides::default(),
        audio_input_buffer_frames: 1024,
        extra_midi_inputs: Vec::new(),
        extra_midi_routes: Vec::new(),
        midi_clock_master: None,
        midi_clock_slave: None,
        device_profile_dir: "devices".into(),
    };

    let total_frames = (total_seconds * f64::from(SAMPLE_RATE)).round() as u64;
    neume_live::runtime::render_offline(
        session,
        plugins,
        &options,
        SAMPLE_RATE,
        FRAMES_PER_BLOCK,
        total_frames,
    )
    .unwrap_or_else(|e| panic!("render_offline {fixture}: {e}"))
}

/// Convert an interleaved stereo `f32` buffer to a 16-bit PCM WAV at
/// `path`. Matches the encoding `runtime::write_stereo_wav` produces
/// so reading back the golden round-trips exactly.
fn write_golden_wav(path: &Path, samples: &[f32]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("create_dir_all {}: {e}", parent.display()));
    }
    let spec = WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut w = WavWriter::create(path, spec)
        .unwrap_or_else(|e| panic!("hound create {}: {e}", path.display()));
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        w.write_sample(v)
            .unwrap_or_else(|e| panic!("hound write {}: {e}", path.display()));
    }
    w.finalize()
        .unwrap_or_else(|e| panic!("hound finalize {}: {e}", path.display()));
}

/// Read a golden WAV back into a normalised `f32` buffer in `[-1.0, 1.0]`.
/// The harness uses 16-bit PCM stereo at `SAMPLE_RATE` for every
/// golden; mismatches are a hard assertion failure rather than a soft
/// resample.
fn read_golden_wav(path: &Path) -> (WavSpec, Vec<f32>) {
    let mut r =
        WavReader::open(path).unwrap_or_else(|e| panic!("hound open {}: {e}", path.display()));
    let spec = r.spec();
    assert_eq!(
        spec.channels,
        2,
        "golden {} must be stereo, got {} channels",
        path.display(),
        spec.channels,
    );
    assert_eq!(
        spec.sample_rate,
        SAMPLE_RATE,
        "golden {} must be {} Hz, got {}",
        path.display(),
        SAMPLE_RATE,
        spec.sample_rate,
    );
    assert_eq!(
        spec.bits_per_sample,
        16,
        "golden {} must be 16-bit PCM, got {} bits",
        path.display(),
        spec.bits_per_sample,
    );
    let scale = 1.0_f32 / f32::from(i16::MAX);
    let samples: Vec<f32> = r
        .samples::<i16>()
        .map(|s| s.unwrap_or_else(|e| panic!("hound read {}: {e}", path.display())))
        .map(|s| f32::from(s) * scale)
        .collect();
    (spec, samples)
}

/// Convert a linear amplitude ratio to dB. Floors at -120 dB so we
/// never feed `-inf` into the tolerance comparison when one side is
/// pure silence.
fn ratio_to_db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

/// Block RMS over an interleaved stereo buffer for one block window.
fn block_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sq = 0.0_f64;
    for s in samples {
        sq += f64::from(*s) * f64::from(*s);
    }
    (sq / samples.len() as f64).sqrt() as f32
}

/// Peak absolute amplitude across an interleaved buffer.
fn peak(samples: &[f32]) -> f32 {
    let mut p = 0.0_f32;
    for s in samples {
        let a = s.abs();
        if a > p {
            p = a;
        }
    }
    p
}

/// Resolve a tolerance override from the `NEUME_GOLDEN_<KIND>_TOL_DB`
/// environment variable, falling back to the supplied default. Lets a
/// CI environment loosen tolerances without rewriting the source.
fn tol_override(env_key: &str, default: f32) -> f32 {
    std::env::var(env_key)
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(default)
}

/// Assert that rendering `fixture` for `total_seconds` of audio
/// matches the checked-in WAV at `golden` within RMS/peak dB
/// tolerances. When `WRITE_GOLDEN=1` is set in the environment, the
/// golden is (re)written from the freshly rendered buffer instead and
/// the assertion still runs against the just-written file to confirm
/// the round-trip survives 16-bit quantisation.
fn assert_render_matches_golden(
    fixture: &str,
    golden: &str,
    total_seconds: f64,
    rms_tol_db: f32,
    peak_tol_db: f32,
) {
    let rms_tol = tol_override("NEUME_GOLDEN_RMS_TOL_DB", rms_tol_db);
    let peak_tol = tol_override("NEUME_GOLDEN_PEAK_TOL_DB", peak_tol_db);

    let samples = render_fixture(fixture, total_seconds);

    // No NaN / Inf anywhere in the render. A single bad sample
    // anywhere in the path means the comparison below is meaningless.
    for (i, s) in samples.iter().enumerate() {
        assert!(
            s.is_finite(),
            "render {fixture}: non-finite sample at index {i}: {s}",
        );
    }

    let golden_path = fixture_path(golden);
    let regen =
        std::env::var("WRITE_GOLDEN").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    if regen {
        eprintln!(
            "WRITE_GOLDEN: regenerating {} ({} samples)",
            golden_path.display(),
            samples.len(),
        );
        write_golden_wav(&golden_path, &samples);
    }

    let (_spec, golden_samples) = read_golden_wav(&golden_path);

    // Sample count must match within +/- one block (the renderer
    // rounds `total_frames` from the seconds argument, and the
    // 16-bit golden was written from the same rounded count). One
    // block of slack absorbs any future change to the render loop's
    // tail handling without masking a real drift.
    let block_samples = (FRAMES_PER_BLOCK as usize) * 2;
    let len_diff = samples.len().abs_diff(golden_samples.len());
    assert!(
        len_diff <= block_samples,
        "{fixture}: sample-count mismatch: got {}, golden {}, diff {} > 1 block ({})",
        samples.len(),
        golden_samples.len(),
        len_diff,
        block_samples,
    );

    let n = samples.len().min(golden_samples.len());
    let lhs = &samples[..n];
    let rhs = &golden_samples[..n];

    // Per-block RMS check. We slide a block-sized window over both
    // buffers and compare the dB difference of the local RMS values.
    // Skipping silent windows on both sides avoids false positives in
    // pre-roll / tails where amplitude is tiny on both sides and the
    // dB gap blows up despite matching to within +/-1 LSB.
    let silence_floor = 1e-4_f32;
    let mut max_block_db = 0.0_f32;
    let mut worst_block: usize = 0;
    let mut offset = 0;
    let mut block_index = 0;
    while offset < n {
        let end = (offset + block_samples).min(n);
        let a = block_rms(&lhs[offset..end]);
        let b = block_rms(&rhs[offset..end]);
        if a > silence_floor || b > silence_floor {
            let db = (ratio_to_db(a) - ratio_to_db(b)).abs();
            if db > max_block_db {
                max_block_db = db;
                worst_block = block_index;
            }
        }
        offset = end;
        block_index += 1;
    }
    assert!(
        max_block_db <= rms_tol,
        "{fixture}: per-block RMS exceeded tolerance: worst block {worst_block} at {max_block_db:.3} dB > {rms_tol:.3} dB",
    );

    // Master peak check.
    let render_peak = peak(lhs);
    let golden_peak = peak(rhs);
    if render_peak > silence_floor || golden_peak > silence_floor {
        let peak_db = (ratio_to_db(render_peak) - ratio_to_db(golden_peak)).abs();
        assert!(
            peak_db <= peak_tol,
            "{fixture}: master peak exceeded tolerance: |{render_peak:.4} vs {golden_peak:.4}| = {peak_db:.3} dB > {peak_tol:.3} dB",
        );
    }
}

// =============== Fixtures ===============

#[test]
fn golden_synth_simple() {
    assert_render_matches_golden(
        "synth_simple.neu",
        "synth_simple.wav",
        4.0,
        DEFAULT_RMS_TOL_DB,
        DEFAULT_PEAK_TOL_DB,
    );
}

#[test]
fn golden_synth_with_send() {
    assert_render_matches_golden(
        "synth_with_send.neu",
        "synth_with_send.wav",
        4.0,
        DEFAULT_RMS_TOL_DB,
        DEFAULT_PEAK_TOL_DB,
    );
}

#[test]
fn golden_synth_groups() {
    assert_render_matches_golden(
        "synth_groups.neu",
        "synth_groups.wav",
        4.0,
        DEFAULT_RMS_TOL_DB,
        DEFAULT_PEAK_TOL_DB,
    );
}

#[test]
fn golden_tempo_ramp() {
    // 4 bars at the 60->120 ramp ends ~5.5 s; render 6 s.
    assert_render_matches_golden(
        "tempo_ramp.neu",
        "tempo_ramp.wav",
        6.0,
        DEFAULT_RMS_TOL_DB,
        DEFAULT_PEAK_TOL_DB,
    );
}

#[test]
fn golden_click_only() {
    // Click-only session: 1-bar count-in plus 2 bars of click at 120
    // BPM. Total 3 bars = 6 s. Click is a brief transient so allow a
    // slightly wider RMS tolerance.
    assert_render_matches_golden(
        "click_only.neu",
        "click_only.wav",
        6.0,
        0.75,
        DEFAULT_PEAK_TOL_DB,
    );
}

#[test]
fn golden_multi_voice_arrangement() {
    assert_render_matches_golden(
        "multi_voice_arrangement.neu",
        "multi_voice_arrangement.wav",
        4.0,
        DEFAULT_RMS_TOL_DB,
        DEFAULT_PEAK_TOL_DB,
    );
}

// =============== Meta-test ===============

/// `WRITE_GOLDEN=1` regen mode must produce a golden whose own
/// assertion subsequently passes. We exercise the regen path in a
/// scratch directory rather than touching the checked-in WAVs.
#[test]
fn write_golden_regen_round_trips() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let scratch = tmp.path().join("scratch.wav");

    // Render once, write the scratch golden, then read it back and
    // compare per-block RMS + peak against the same in-memory buffer.
    // This is exactly the path `WRITE_GOLDEN=1` exercises in the
    // fixture tests; if it ever fails, regen is broken.
    let samples = render_fixture("synth_simple.neu", 2.0);
    write_golden_wav(&scratch, &samples);

    let (spec, golden_samples) = read_golden_wav(&scratch);
    assert_eq!(spec.sample_rate, SAMPLE_RATE);
    assert_eq!(spec.channels, 2);

    let block_samples = (FRAMES_PER_BLOCK as usize) * 2;
    let n = samples.len().min(golden_samples.len());
    let lhs = &samples[..n];
    let rhs = &golden_samples[..n];

    // 16-bit PCM round-trip noise is bounded by 1 LSB ~= 1/32767;
    // at -80 dB FS-ish. A 0.5 dB tolerance is more than enough.
    let silence_floor = 1e-4_f32;
    let mut offset = 0;
    while offset < n {
        let end = (offset + block_samples).min(n);
        let a = block_rms(&lhs[offset..end]);
        let b = block_rms(&rhs[offset..end]);
        if a > silence_floor || b > silence_floor {
            let db = (ratio_to_db(a) - ratio_to_db(b)).abs();
            assert!(
                db <= 0.5,
                "round-trip per-block RMS drift {db:.3} dB exceeds 0.5 dB at offset {offset}",
            );
        }
        offset = end;
    }
}
