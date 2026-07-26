//! Low-level control-range regression checks for the microhouse example.
//!
//! Package-aware scheduling and live-session construction are tested in
//! `neume-cli/tests/microhouse_structural_harmony.rs`, at the application
//! composition boundary that owns tonal structural realization.

use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn microhouse_gain_lfos_realize_the_documented_plain_ranges() {
    let src = std::fs::read_to_string(
        workspace_root().join("examples/compositions/microhouse_d_dorian.neu"),
    )
    .unwrap();
    let program = neume_dsl::parse(&src).unwrap();

    for (host, expected_min, expected_max) in [
        ("sub", 0.56_f32, 0.92_f32),
        ("pad", 0.14, 0.22),
        ("stab", 0.21, 0.29),
        ("air", 0.14, 0.18),
    ] {
        let expr = program
            .statements
            .iter()
            .find_map(|statement| match statement {
                neume_dsl::Stmt::ParamMapping {
                    host: candidate,
                    param,
                    expr,
                    ..
                } if candidate == host && param == "gain" => Some(expr),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {host}.gain mapping"));
        // The authored center/depth values are normalized. Mapping
        // `(center ± depth)` through the synth gain range `0.0..=1.5`
        // yields the deliberately lowered plain ranges above.
        let evaluator =
            neume_live::ParamEvaluator::from_expr(expr, (0.0, 1.5)).expect("compile gain LFO");

        let mut actual_min = f32::INFINITY;
        let mut actual_max = f32::NEG_INFINITY;
        for step in 0..10_000 {
            let phase = f64::from(step) / 10_000.0;
            let value = evaluator.sample(phase / 2.033, (0.0, 1.5));
            actual_min = actual_min.min(value);
            actual_max = actual_max.max(value);
        }

        assert!(
            (actual_min - expected_min).abs() < 0.002,
            "{host}.gain min: expected {expected_min}, got {actual_min}",
        );
        assert!(
            (actual_max - expected_max).abs() < 0.002,
            "{host}.gain max: expected {expected_max}, got {actual_max}",
        );
    }

    let attack = program
        .statements
        .iter()
        .find_map(|statement| match statement {
            neume_dsl::Stmt::ParamMapping {
                host, param, expr, ..
            } if host == "pad" && param == "amp_attack" => Some(expr),
            _ => None,
        })
        .expect("pad amplitude-attack mapping");
    let attack = neume_live::ParamEvaluator::from_expr(attack, (0.0, 10.0))
        .expect("compile pad amplitude attack")
        .sample(0.0, (0.0, 10.0));
    assert!((attack - 1.35).abs() < f32::EPSILON);
}
