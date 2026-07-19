//! Per-composition drift pins for the largest shipped pieces.
//!
//! `example_drift.rs` walks the whole example tree and would catch a
//! parse, schedule, or denote regression in these files, but only as an
//! aggregate failure. The master compositions are hundreds of lines and
//! exercise tempo ramps, param automation, submix groups, and sends the
//! smaller fixtures do not, so each one gets its own named test here:
//! a failure points directly at the offending composition.

use std::path::PathBuf;

use neume_dsl::{denote::denote, schedule::schedule, walk::parse};

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .expect("crates parent")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

/// Assert one composition parses, schedules, and denotes cleanly,
/// naming the file and the failing stage on any failure.
fn assert_composition_clean(rel: &str) {
    let path = workspace_root().join(rel);
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    let prog = parse(&src).unwrap_or_else(|e| panic!("{rel}: parse failed: {e:?}"));
    schedule(&prog).unwrap_or_else(|e| panic!("{rel}: schedule failed: {e:?}"));
    denote(&prog).unwrap_or_else(|e| panic!("{rel}: denote failed: {e:?}"));

    // Guard against a silently truncated composition: a hundreds-of-line
    // master must not parse to a near-empty Program.
    assert!(
        !prog.statements.is_empty(),
        "{rel}: parsed to an empty Program"
    );
}

#[test]
fn night_axis_master_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_master.neu");
}

#[test]
fn night_axis_i_zcell_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_i_zcell.neu");
}

#[test]
fn night_axis_ii_polymodal_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_ii_polymodal.neu");
}

#[test]
fn night_axis_iii_alpha_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_iii_alpha.neu");
}

#[test]
fn night_axis_iv_reflection_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_iv_reflection.neu");
}

#[test]
fn night_axis_v_inversion_is_clean() {
    assert_composition_clean("examples/compositions/night_axis/night_axis_v_inversion.neu");
}

#[test]
fn telluric_01_axis_is_clean() {
    assert_composition_clean("examples/compositions/telluric_01_axis.neu");
}
