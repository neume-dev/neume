//! Reaper project (`.rpp`) emitter.
//!
//! Reaper's project file is plain text built from `<TAG ...>` blocks.
//! This module emits a minimal but functional project: one `TRACK`
//! per voice, each holding a single in-project MIDI item with the
//! source pattern's events encoded as Reaper's
//! `E offset stat data1 data2` lines.
//!
//! Device chains, automation, and routing are out of scope. The goal
//! is round-trip of the note data into Reaper for further editing.
//!
//! # Structured emission
//!
//! Every byte written goes through a typed `RppNode` ADT.
//! [`build_project`] folds the voices into a single `RppNode` tree;
//! [`emit_node`] writes that tree to a byte buffer via a single
//! recursive traversal. No `format!`-as-source, no scattered
//! `writeln!` against an output buffer outside the emit traversal.

use std::path::Path;

use neume_core::ticks::{BAR, Ticks};
use neume_core::{MidiEvent, Pattern};

use crate::report::TargetDiagnosticDescriptor;

/// Export-report diagnostics owned by the Reaper project writer.
pub const RPP_REPORT_DIAGNOSTICS: &[TargetDiagnosticDescriptor] = &[
    TargetDiagnosticDescriptor::new(
        "neume_output::rpp",
        "rpp.device_graph_not_emitted",
        "RPP output does not encode device chains, sends, or explicit routing",
    ),
    TargetDiagnosticDescriptor::new(
        "neume_output::rpp",
        "rpp.automation_not_emitted",
        "RPP output does not encode control or tempo automation",
    ),
];

const REAPER_PPQ: u32 = 960;

fn ticks_to_seconds(ticks: Ticks, ppq: u32, bpm: f64) -> f64 {
    (ticks as f64) / f64::from(ppq) / bpm * 60.0
}

fn ticks_to_rppq(ticks: Ticks, ppq: u32) -> i64 {
    ((ticks as f64) * f64::from(REAPER_PPQ) / f64::from(ppq)).round() as i64
}

/// Settings for [`write_rpp`].
#[derive(Clone, Debug)]
pub struct RppOptions<'a> {
    /// Tempo embedded in the project header.
    pub bpm: f64,
    /// Source pattern PPQ.
    pub ppq: u32,
    /// Tick length of one bar; used to anchor the empty-pattern fallback.
    pub bar_ticks: Ticks,
    /// `PROJTITLE` value.
    pub project_title: &'a str,
}

impl Default for RppOptions<'_> {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            ppq: 480,
            bar_ticks: BAR,
            project_title: "neume",
        }
    }
}

/// One element of the Reaper-project tree. Either a leaf scalar
/// expression (a single line beginning with an UPPERCASE tag) or a
/// container `<TAG ...>` block holding child nodes.
#[derive(Clone, Debug)]
enum RppNode {
    /// A scalar `TAG arg1 arg2 ...` line.
    Scalar {
        tag: &'static str,
        args: Vec<String>,
    },
    /// A `<TAG arg1 ...>` block with children, terminated by `>`.
    Block {
        tag: &'static str,
        args: Vec<String>,
        children: Vec<RppNode>,
    },
}

/// Convert a value into the wire representation Reaper expects.
/// Strings get double-quoted; everything else passes through.
fn rpp_str(s: &str) -> String {
    format!("\"{s}\"")
}

fn pattern_to_event_nodes(pat: &Pattern<MidiEvent>, ppq: u32) -> Vec<RppNode> {
    #[derive(Copy, Clone)]
    struct Msg {
        tick: i64,
        priority: u8,
        status: u8,
        data1: u8,
        data2: u8,
    }
    let mut msgs: Vec<Msg> = Vec::with_capacity(pat.len() * 2);
    for ev in pat.events() {
        let on_status = 0x90 | (ev.channel() & 0x0F);
        let off_status = 0x80 | (ev.channel() & 0x0F);
        msgs.push(Msg {
            tick: ticks_to_rppq(ev.start_tick(), ppq),
            priority: 0,
            status: on_status,
            data1: ev.pitch(),
            data2: ev.velocity(),
        });
        msgs.push(Msg {
            tick: ticks_to_rppq(ev.start_tick() + ev.duration_ticks(), ppq),
            priority: 1,
            status: off_status,
            data1: ev.pitch(),
            data2: 0,
        });
    }
    msgs.sort_by_key(|m| (m.tick, m.priority));
    let mut out: Vec<RppNode> = Vec::with_capacity(msgs.len());
    let mut cursor: i64 = 0;
    for m in msgs {
        let delta = (m.tick - cursor).max(0);
        out.push(RppNode::Scalar {
            tag: "E",
            args: vec![
                delta.to_string(),
                format!("{:02x}", m.status),
                format!("{:02x}", m.data1),
                format!("{:02x}", m.data2),
            ],
        });
        cursor = m.tick;
    }
    // Reaper's End-of-Track meta event.
    out.push(RppNode::Scalar {
        tag: "E",
        args: vec!["0".into(), "b0".into(), "7b".into(), "00".into()],
    });
    out
}

fn end_ticks(pat: &Pattern<MidiEvent>, fallback: Ticks) -> Ticks {
    pat.events()
        .iter()
        .map(|e| e.start_tick() + e.duration_ticks())
        .max()
        .unwrap_or(fallback)
}

fn build_project(voices: &[(&str, &Pattern<MidiEvent>)], opts: &RppOptions<'_>) -> RppNode {
    let header_children = vec![
        RppNode::Scalar {
            tag: "RIPPLE",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "GROUPOVERRIDE",
            args: vec!["0".into(), "0".into(), "0".into()],
        },
        RppNode::Scalar {
            tag: "TEMPO",
            args: vec![format!("{:.6}", opts.bpm), "4".into(), "4".into()],
        },
        RppNode::Scalar {
            tag: "PROJTITLE",
            args: vec![rpp_str(opts.project_title)],
        },
        RppNode::Scalar {
            tag: "PROJOFFS",
            args: vec!["0".into(), "0".into()],
        },
    ];

    let mut children = header_children;
    for (name, pat) in voices {
        children.push(build_track(name, pat, opts));
    }

    RppNode::Block {
        tag: "REAPER_PROJECT",
        args: vec!["0.1".into(), rpp_str("7.0/neume"), "1700000000".into()],
        children,
    }
}

fn build_track(name: &str, pat: &Pattern<MidiEvent>, opts: &RppOptions<'_>) -> RppNode {
    let item_end_ticks = end_ticks(pat, opts.bar_ticks);
    let item_end_seconds = ticks_to_seconds(item_end_ticks, opts.ppq, opts.bpm);

    let track_children = vec![
        RppNode::Scalar {
            tag: "NAME",
            args: vec![rpp_str(name)],
        },
        RppNode::Scalar {
            tag: "PEAKCOL",
            args: vec!["16576".into(), "1".into()],
        },
        RppNode::Scalar {
            tag: "BEAT",
            args: vec!["-1".into()],
        },
        RppNode::Scalar {
            tag: "AUTOMODE",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "VOLPAN",
            args: vec!["1".into(), "0".into(), "-1".into(), "-1".into(), "1".into()],
        },
        RppNode::Scalar {
            tag: "MUTESOLO",
            args: vec!["0".into(), "0".into(), "0".into()],
        },
        RppNode::Scalar {
            tag: "IPHASE",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "ISBUS",
            args: vec!["0".into(), "0".into()],
        },
        RppNode::Scalar {
            tag: "BUSCOMP",
            args: vec!["0".into(), "0".into(), "0".into(), "0".into(), "0".into()],
        },
        RppNode::Scalar {
            tag: "SHOWINMIX",
            args: vec![
                "1".into(),
                "0.6667".into(),
                "0.5".into(),
                "1".into(),
                "0.5".into(),
                "0".into(),
                "-1".into(),
            ],
        },
        RppNode::Scalar {
            tag: "FREEMODE",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "REC",
            args: vec![
                "0".into(),
                "0".into(),
                "1".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                "0".into(),
            ],
        },
        RppNode::Scalar {
            tag: "VU",
            args: vec!["2".into()],
        },
        RppNode::Scalar {
            tag: "TRACKHEIGHT",
            args: vec!["0".into(); 7],
        },
        RppNode::Scalar {
            tag: "INQ",
            args: vec![
                "0".into(),
                "0".into(),
                "0".into(),
                "0.5".into(),
                "100".into(),
                "0".into(),
                "0".into(),
                "100".into(),
            ],
        },
        RppNode::Scalar {
            tag: "NCHAN",
            args: vec!["2".into()],
        },
        RppNode::Scalar {
            tag: "FX",
            args: vec!["1".into()],
        },
        RppNode::Scalar {
            tag: "TRACKID",
            args: vec![format!("{{{}}}", name.to_uppercase())],
        },
        RppNode::Scalar {
            tag: "PERF",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "MIDIOUT",
            args: vec!["-1".into()],
        },
        RppNode::Scalar {
            tag: "MAINSEND",
            args: vec!["1".into(), "0".into()],
        },
        build_item(name, pat, item_end_seconds, opts),
    ];

    RppNode::Block {
        tag: "TRACK",
        args: Vec::new(),
        children: track_children,
    }
}

fn build_item(
    name: &str,
    pat: &Pattern<MidiEvent>,
    item_end_seconds: f64,
    opts: &RppOptions<'_>,
) -> RppNode {
    let source = RppNode::Block {
        tag: "SOURCE",
        args: vec!["MIDI".into()],
        children: {
            let mut c = vec![RppNode::Scalar {
                tag: "HASDATA",
                args: vec!["1".into(), REAPER_PPQ.to_string(), "QN".into()],
            }];
            c.extend(pattern_to_event_nodes(pat, opts.ppq));
            c
        },
    };

    let item_children = vec![
        RppNode::Scalar {
            tag: "POSITION",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "LENGTH",
            args: vec![format!("{item_end_seconds:.10}")],
        },
        RppNode::Scalar {
            tag: "LOOP",
            args: vec!["1".into()],
        },
        RppNode::Scalar {
            tag: "ALLTAKES",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "FADEIN",
            args: vec![
                "1".into(),
                "0".into(),
                "0".into(),
                "1".into(),
                "0".into(),
                "0".into(),
                "0".into(),
            ],
        },
        RppNode::Scalar {
            tag: "FADEOUT",
            args: vec![
                "1".into(),
                "0".into(),
                "0".into(),
                "1".into(),
                "0".into(),
                "0".into(),
                "0".into(),
            ],
        },
        RppNode::Scalar {
            tag: "MUTE",
            args: vec!["0".into(), "0".into()],
        },
        RppNode::Scalar {
            tag: "SEL",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "IGUID",
            args: vec![format!("{{{}-ITEM}}", name.to_uppercase())],
        },
        RppNode::Scalar {
            tag: "IID",
            args: vec!["1".into()],
        },
        RppNode::Scalar {
            tag: "NAME",
            args: vec![rpp_str(name)],
        },
        RppNode::Scalar {
            tag: "VOLPAN",
            args: vec!["1".into(), "0".into(), "1".into(), "-1".into()],
        },
        RppNode::Scalar {
            tag: "SOFFS",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "PLAYRATE",
            args: vec![
                "1".into(),
                "1".into(),
                "0".into(),
                "-1".into(),
                "0".into(),
                "0.0025".into(),
            ],
        },
        RppNode::Scalar {
            tag: "CHANMODE",
            args: vec!["0".into()],
        },
        RppNode::Scalar {
            tag: "GUID",
            args: vec![format!("{{{}-GUID}}", name.to_uppercase())],
        },
        source,
    ];

    RppNode::Block {
        tag: "ITEM",
        args: Vec::new(),
        children: item_children,
    }
}

/// Deterministic AST → bytes serializer. `depth` controls indentation.
fn emit_node(node: &RppNode, depth: usize, out: &mut Vec<u8>) -> std::io::Result<()> {
    let indent = "  ".repeat(depth);
    match node {
        RppNode::Scalar { tag, args } => {
            out.extend_from_slice(indent.as_bytes());
            out.extend_from_slice(tag.as_bytes());
            for a in args {
                out.push(b' ');
                out.extend_from_slice(a.as_bytes());
            }
            out.push(b'\n');
        }
        RppNode::Block {
            tag,
            args,
            children,
        } => {
            out.extend_from_slice(indent.as_bytes());
            out.push(b'<');
            out.extend_from_slice(tag.as_bytes());
            for a in args {
                out.push(b' ');
                out.extend_from_slice(a.as_bytes());
            }
            out.push(b'\n');
            for child in children {
                emit_node(child, depth + 1, out)?;
            }
            out.extend_from_slice(indent.as_bytes());
            out.push(b'>');
            out.push(b'\n');
        }
    }
    Ok(())
}

/// Write `voices` as a single Reaper `.rpp` project file.
///
/// Each `(name, pattern)` becomes one `TRACK` with a single MIDI
/// item starting at project time 0. The item's length is the
/// pattern's last event-end converted to seconds at `bpm`.
///
/// Internally builds an [`RppNode`] tree and serialises it through
/// a single recursive `emit_node` traversal; the public function
/// performs no string-formatting against the output buffer
/// directly.
pub fn write_rpp(
    voices: &[(&str, &Pattern<MidiEvent>)],
    path: impl AsRef<Path>,
    opts: &RppOptions<'_>,
) -> std::io::Result<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let project = build_project(voices, opts);
    let mut out: Vec<u8> = Vec::new();
    emit_node(&project, 0, &mut out)?;
    std::fs::write(path_ref, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    #[test]
    fn writes_reaper_project_header() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.rpp");
        write_rpp(&[("voice", &p)], &path, &RppOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.starts_with("<REAPER_PROJECT"));
        assert!(body.contains("TEMPO 120.000000 4 4"));
        assert!(body.contains("HASDATA 1 960 QN"));
    }

    #[test]
    fn each_voice_gets_its_own_track_block() {
        let a = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "a");
        let b = Pattern::from_events([MidiEvent::new(0, 240, 64, 100, 0).unwrap()], "b");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi.rpp");
        write_rpp(
            &[("alpha", &a), ("beta", &b)],
            &path,
            &RppOptions::default(),
        )
        .unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert_eq!(body.matches("<TRACK").count(), 2);
        assert!(body.contains("NAME \"alpha\""));
        assert!(body.contains("NAME \"beta\""));
    }

    #[test]
    fn emit_node_is_deterministic_under_repetition() {
        // Same input → byte-identical output (no HashMap iteration
        // order leaking through the serializer).
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path1 = dir.path().join("a.rpp");
        let path2 = dir.path().join("b.rpp");
        write_rpp(&[("voice", &p)], &path1, &RppOptions::default()).unwrap();
        write_rpp(&[("voice", &p)], &path2, &RppOptions::default()).unwrap();
        assert_eq!(
            std::fs::read(&path1).unwrap(),
            std::fs::read(&path2).unwrap()
        );
    }

    #[test]
    fn end_of_track_event_is_always_emitted() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eot.rpp");
        write_rpp(&[("voice", &p)], &path, &RppOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("E 0 b0 7b 00"), "End-of-Track marker missing");
    }
}
