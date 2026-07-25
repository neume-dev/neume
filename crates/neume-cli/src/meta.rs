//! `neume meta FILE.neu` subcommand: prints the program's tempo map.
//!
//! The tempo map is the chronological list of tempo control points
//! the runtime would seed into the transport's `ArcSwap<TempoMap>`.
//! Each point is printed on its own line with `start_tick`, `BPM`,
//! and (when present) the outgoing ramp's `target_tick`, target BPM,
//! and curve.

use std::path::PathBuf;

use clap::Args;
use neume_live::from_program;

use crate::CliError;

/// `neume meta FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct MetaArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Emit the tempo map as machine-readable JSON.
    #[arg(long = "json")]
    pub json: bool,
}

/// Parse `args.file` and print its tempo automation map. Returns the
/// rendered text so the unit tests can snapshot the exact bytes.
pub fn run(args: &MetaArgs) -> Result<(), CliError> {
    let loaded = crate::source::load_program(&args.file)?;
    let prog = loaded.program;
    let session = from_program(&prog, "meta").map_err(|e| match e {
        neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
        other => CliError::FromProgram(other.to_string()),
    })?;
    if args.json {
        println!("{}", render_tempo_map_json(&session.tempo_map)?);
    } else {
        print!("{}", render_tempo_map(&session.tempo_map));
    }
    Ok(())
}

/// Serialize the stable machine-readable tempo-map schema.
pub fn render_tempo_map_json(
    map: &neume_live::session::SessionTempoMap,
) -> Result<String, CliError> {
    Ok(serde_json::to_string_pretty(map)?)
}

/// Pure-function renderer the tests can snapshot.
#[must_use]
pub fn render_tempo_map(map: &neume_live::session::SessionTempoMap) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(&mut out, "tempo map: ppq={}", map.ppq);
    if map.points.is_empty() {
        let _ = writeln!(&mut out, "  (no tempo points; runtime uses default BPM)");
        return out;
    }
    for p in &map.points {
        if let Some(r) = p.ramp.as_ref() {
            let _ = writeln!(
                &mut out,
                "  tick {:>8}  bpm {:>7.2}  ramp -> {} at tick {} (curve {})",
                p.tick, p.bpm, r.target_bpm, r.target_tick, r.curve,
            );
        } else {
            let _ = writeln!(&mut out, "  tick {:>8}  bpm {:>7.2}", p.tick, p.bpm);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_live::session::{SessionTempoMap, SessionTempoPoint, SessionTempoRamp};

    #[test]
    fn renders_constant_map() {
        let map = SessionTempoMap {
            ppq: 480,
            points: vec![SessionTempoPoint {
                tick: 0,
                bpm: 120.0,
                ramp: None,
            }],
        };
        let s = render_tempo_map(&map);
        assert!(s.contains("ppq=480"), "{s}");
        assert!(s.contains("tick        0"), "{s}");
        assert!(s.contains("bpm  120.00"), "{s}");
    }

    #[test]
    fn renders_ramp() {
        let map = SessionTempoMap {
            ppq: 480,
            points: vec![
                SessionTempoPoint {
                    tick: 0,
                    bpm: 92.0,
                    ramp: Some(SessionTempoRamp {
                        target_tick: 30720,
                        target_bpm: 140.0,
                        curve: "ease-in-out".into(),
                    }),
                },
                SessionTempoPoint {
                    tick: 30720,
                    bpm: 140.0,
                    ramp: None,
                },
            ],
        };
        let s = render_tempo_map(&map);
        assert!(
            s.contains("ramp -> 140 at tick 30720 (curve ease-in-out)"),
            "{s}"
        );
    }

    #[test]
    fn json_schema_has_ppq_and_points_array() {
        let map = SessionTempoMap {
            ppq: 960,
            points: vec![SessionTempoPoint {
                tick: 0,
                bpm: 92.0,
                ramp: None,
            }],
        };
        let value: serde_json::Value =
            serde_json::from_str(&render_tempo_map_json(&map).unwrap()).unwrap();
        assert_eq!(value["ppq"], 960);
        assert!(value["points"].is_array());
        assert!(value["points"][0]["ramp"].is_null());
    }
}
