//! Mixer arithmetic: volume / pan / sends applied per audio block.
//!
//! The mixer is intentionally pure (no I/O, no allocations on the
//! audio path). The audio thread holds per-track gain state and
//! calls [`mix_block`] each block to fold a track's output into the
//! master sum.

use crate::track::{Track, TrackKind};

/// Convert a dB value to a linear gain factor.
#[must_use]
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Pan law: equal-power constant-gain.
///
/// `pan` is in `-1.0..=1.0`; returns `(left_gain, right_gain)` with
/// `left^2 + right^2 == 1.0`.
#[must_use]
pub fn pan_law(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let theta = (p + 1.0) * std::f32::consts::FRAC_PI_4; // [0, π/2]
    (theta.cos(), theta.sin())
}

/// Mix one stereo-interleaved track buffer into a stereo master at
/// the track's volume / pan, returning the per-channel post-fader
/// peak. `master` and `track_buf` must be the same length and an
/// even number of samples (stereo interleaved).
///
/// Muted tracks are skipped. Solo tracks are mixed regardless of
/// mute; non-solo tracks are skipped if any solo flag is set in
/// `any_solo`.
pub fn mix_block(
    track: &Track,
    track_buf: &[f32],
    master: &mut [f32],
    any_solo: bool,
) -> (f32, f32) {
    debug_assert_eq!(track_buf.len(), master.len());
    debug_assert_eq!(track_buf.len() % 2, 0);

    if track.mute && !track.solo {
        return (0.0, 0.0);
    }
    if any_solo && !track.solo {
        return (0.0, 0.0);
    }
    if !matches!(
        track.kind,
        TrackKind::Audio | TrackKind::Send | TrackKind::Master
    ) {
        return (0.0, 0.0);
    }

    let gain = db_to_gain(track.volume_db);
    let (lpan, rpan) = pan_law(track.pan);
    let l_gain = gain * lpan;
    let r_gain = gain * rpan;

    let mut peak_l: f32 = 0.0;
    let mut peak_r: f32 = 0.0;
    let mut i = 0;
    while i + 1 < track_buf.len() {
        let l = track_buf[i] * l_gain;
        let r = track_buf[i + 1] * r_gain;
        master[i] += l;
        master[i + 1] += r;
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
        i += 2;
    }
    (peak_l, peak_r)
}

/// `true` if any track in `tracks` has `solo` set.
#[must_use]
pub fn any_solo(tracks: &[Track]) -> bool {
    tracks.iter().any(|t| t.solo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Track;

    #[test]
    fn db_to_gain_unity() {
        let g = db_to_gain(0.0);
        assert!((g - 1.0).abs() < 1e-6);
    }

    #[test]
    fn db_to_gain_minus_six_is_half() {
        let g = db_to_gain(-6.0);
        assert!((g - 0.501_19f32).abs() < 1e-4);
    }

    #[test]
    fn pan_centred_equal_power() {
        let (l, r) = pan_law(0.0);
        assert!((l - r).abs() < 1e-6);
        assert!((l * l + r * r - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pan_hard_left_silences_right() {
        let (_, r) = pan_law(-1.0);
        assert!(r.abs() < 1e-6);
    }

    #[test]
    fn mix_block_accumulates_into_master() {
        let mut t = Track::audio("loop", 0);
        t.volume_db = 0.0;
        t.pan = 0.0;
        let track_buf = vec![0.5f32; 8]; // 4 stereo frames.
        let mut master = vec![0.0f32; 8];
        let (pl, pr) = mix_block(&t, &track_buf, &mut master, false);
        assert!(pl > 0.0 && pr > 0.0);
        assert!(master.iter().all(|s| *s > 0.0));
    }

    #[test]
    fn muted_track_contributes_zero() {
        let mut t = Track::audio("loop", 0);
        t.mute = true;
        let track_buf = vec![0.5f32; 8];
        let mut master = vec![0.0f32; 8];
        let (pl, pr) = mix_block(&t, &track_buf, &mut master, false);
        assert!(pl.abs() < f32::EPSILON);
        assert!(pr.abs() < f32::EPSILON);
        assert!(master.iter().all(|s| s.abs() < f32::EPSILON));
    }

    #[test]
    fn non_solo_silenced_when_any_solo() {
        let mut t = Track::audio("loop", 0);
        let track_buf = vec![0.5f32; 8];
        let mut master = vec![0.0f32; 8];
        let (pl, _) = mix_block(&t, &track_buf, &mut master, true);
        assert!(pl.abs() < f32::EPSILON);
        t.solo = true;
        let (pl2, _) = mix_block(&t, &track_buf, &mut master, true);
        assert!(pl2 > 0.0);
    }

    #[test]
    fn db_to_gain_plus_six_db_is_about_two() {
        let g = db_to_gain(6.0);
        assert!((g - 1.995_262_3).abs() < 1e-3, "got {g}");
    }

    #[test]
    fn pan_centre_equals_sqrt_half() {
        let (l, r) = pan_law(0.0);
        let s = (0.5f32).sqrt();
        assert!((l - s).abs() < 1e-6);
        assert!((r - s).abs() < 1e-6);
    }

    #[test]
    fn pan_full_left_is_unity_left_zero_right() {
        let (l, r) = pan_law(-1.0);
        assert!((l - 1.0).abs() < 1e-6);
        assert!(r.abs() < 1e-6);
    }

    #[test]
    fn pan_full_right_is_zero_left_unity_right() {
        let (l, r) = pan_law(1.0);
        assert!(l.abs() < 1e-6);
        assert!((r - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pan_law_conserves_energy_across_range() {
        for k in -10..=10 {
            let pan = k as f32 / 10.0;
            let (l, r) = pan_law(pan);
            let e = l * l + r * r;
            assert!((e - 1.0).abs() < 1e-6, "pan={pan} l={l} r={r} e={e}");
        }
    }

    #[test]
    fn mix_block_at_unity_pan_centre_applies_sqrt_half() {
        let mut t = Track::audio("loop", 0);
        t.volume_db = 0.0;
        t.pan = 0.0;
        let track_buf = vec![1.0f32; 8];
        let mut master = vec![0.0f32; 8];
        mix_block(&t, &track_buf, &mut master, false);
        let expected = (0.5f32).sqrt();
        for s in &master {
            assert!((s - expected).abs() < 1e-6, "expected ~{expected}, got {s}");
        }
    }

    #[test]
    fn mix_block_skips_muted_track_when_no_solo() {
        let mut t = Track::audio("loop", 0);
        t.mute = true;
        let track_buf = vec![1.0f32; 4];
        let mut master = vec![0.0f32; 4];
        let (pl, pr) = mix_block(&t, &track_buf, &mut master, false);
        assert!(pl == 0.0 && pr == 0.0);
        assert!(master.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn mix_block_skips_non_solo_when_any_solo_true() {
        let t = Track::audio("loop", 0);
        let track_buf = vec![1.0f32; 4];
        let mut master = vec![0.0f32; 4];
        let (pl, pr) = mix_block(&t, &track_buf, &mut master, true);
        assert!(pl == 0.0 && pr == 0.0);
        assert!(master.iter().all(|s| *s == 0.0));
    }
}
