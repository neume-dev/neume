//! Convert a parsed `neume_dsl::Program` into a Session.
//!
//! The mapping is:
//!
//! - Every `voice <name> on <bus> = mini_string` becomes a track
//!   named `<name>` with one clip in scene 0 (or in every scene whose
//!   section references the voice).
//! - Every `section "<id>" ...` becomes a scene named `<id>`.
//! - Each voice's track is tagged with a routing string derived from
//!   its bus declaration: `"synth:<preset>"`, `"midi:<port>"`,
//!   `"osc:<addr>"`, `"device:<profile>"`, or `"cv:<pin>"`. The live
//!   runtime parses these strings and dispatches events accordingly.
//! - Voices whose `on <bus>` clause names an undeclared bus, or
//!   whose bus uses a body the runtime can't audition (a projection
//!   chain), fall back to the built-in synth so the session is
//!   always audible by default.
//! - Bus names containing `drums`, `kit`, `perc`, or `percussion`
//!   are routed to MIDI channel 10 so the synth's drum kit takes
//!   over; everything else uses channel 1.

use std::collections::HashMap;

use neume_core::ticks::{BAR, Ticks};
use neume_dsl::ast::{BusBody, BusTargetKind, SectionVoices};
use neume_dsl::{Program, Schedule, ScheduleError, Stmt, schedule};

use crate::clip::Clip;
use crate::session::Session;
use crate::track::Track;

/// Failure modes for [`from_program`].
#[derive(Debug, thiserror::Error)]
pub enum FromProgramError {
    /// The underlying `neume_dsl::schedule` call failed.
    #[error(transparent)]
    Schedule(#[from] ScheduleError),
}

/// Resolved bus destination + channel.
#[derive(Clone, Debug)]
struct BusRoute {
    /// `Track.output` routing string (e.g. `"synth:default"`).
    output: String,
    /// MIDI channel (`0..=15`).
    midi_channel: u8,
}

/// Build a `Session` from a parsed `Program`. Voices' scheduled
/// patterns become MIDI clips; sections become scenes.
pub fn from_program(prog: &Program, name: &str) -> Result<Session, FromProgramError> {
    let sched: Schedule = schedule(prog)?;
    let mut session = Session::new(name);

    // 0. Build a bus registry from BusDecl statements.
    let buses = collect_buses(prog);

    // 1. Add a track per scheduled voice, in source order. Resolve
    //    each voice's bus name through the registry.
    let mut track_index_by_voice: HashMap<String, usize> = HashMap::new();
    let voice_buses = collect_voice_buses(prog);
    for voice_name in sched.voices.keys() {
        let bus_name = voice_buses.get(voice_name);
        let route = bus_name.map_or_else(default_synth_route, |bn| {
            resolve_route(bn, &buses)
        });
        let mut track = Track::midi(voice_name, 0);
        track.output = route.output;
        track.midi_channel = route.midi_channel;
        let idx = session.add_track(track);
        track_index_by_voice.insert(voice_name.clone(), idx);
    }

    // 2. Add a scene per section, in source order.
    let mut scene_index_by_name: HashMap<String, usize> = HashMap::new();
    for plan in &sched.sections {
        if scene_index_by_name.contains_key(&plan.name) {
            continue;
        }
        let idx = session.add_scene(&plan.name);
        scene_index_by_name.insert(plan.name.clone(), idx);
    }
    if session.scene_count() == 0 && session.track_count() > 0 {
        session.add_scene("A");
    }

    // 3. For each voice, drop the scheduled Pattern into every scene
    //    whose section names it (or scene 0 if no section names it).
    for (voice_name, pattern) in &sched.voices {
        let Some(track_idx) = track_index_by_voice.get(voice_name).copied() else {
            continue;
        };
        let scenes_for_voice: Vec<usize> = sched
            .sections
            .iter()
            .filter(|plan| match &plan.voices {
                SectionVoices::Named { names } => names.iter().any(|n| n == voice_name),
                SectionVoices::All => true,
                SectionVoices::Unspecified => false,
            })
            .filter_map(|plan| scene_index_by_name.get(&plan.name).copied())
            .collect();
        let targets = if scenes_for_voice.is_empty() {
            vec![0]
        } else {
            scenes_for_voice
        };
        for scene_idx in targets {
            let clip = Clip::Midi {
                name: voice_name.clone(),
                pattern: pattern.clone(),
                loop_ticks: ceil_bar(pattern.duration_ticks().max(BAR)),
            };
            session.set_clip(track_idx, scene_idx, clip);
        }
    }

    // 4. Surface every declared voice (even those that didn't reach
    //    the schedule because their body wasn't a mini string) so the
    //    user can attach a clip later.
    for stmt in &prog.statements {
        if let Stmt::VoiceDecl { name, bus, .. } = stmt {
            if !track_index_by_voice.contains_key(name) {
                let route = resolve_route(bus, &buses);
                let scenes = session.scene_count();
                let mut track = Track::midi(name, scenes);
                track.output = route.output;
                track.midi_channel = route.midi_channel;
                let idx = session.add_track(track);
                track_index_by_voice.insert(name.clone(), idx);
            }
        }
    }

    Ok(session)
}

fn collect_buses(prog: &Program) -> HashMap<String, BusRoute> {
    let mut map = HashMap::new();
    for stmt in &prog.statements {
        if let Stmt::BusDecl { name, body, attrs } = stmt {
            let mut route = match body {
                BusBody::Target(t) => match t.kind {
                    BusTargetKind::Synth => BusRoute {
                        output: synth_output(&t.value, name),
                        midi_channel: synth_channel_for(name, &t.value),
                    },
                    BusTargetKind::Midi => BusRoute {
                        output: format!("midi:{}", t.value),
                        midi_channel: drum_channel_or_default(name),
                    },
                    BusTargetKind::Osc => BusRoute {
                        output: format!("osc:{}", t.value),
                        midi_channel: 0,
                    },
                    BusTargetKind::Device => BusRoute {
                        output: format!("device:{}", t.value),
                        midi_channel: drum_channel_or_default(name),
                    },
                    BusTargetKind::Cv => BusRoute {
                        output: format!("cv:{}", t.value),
                        midi_channel: 0,
                    },
                },
                // Projection chains terminate somewhere else, so we
                // cannot resolve them statically here; fall back to
                // the synth so the bus is still audible.
                BusBody::Projection(_) => BusRoute {
                    output: synth_output("", name),
                    midi_channel: synth_channel_for(name, ""),
                },
            };
            // `@ ch=N` attribute overrides the inferred channel.
            for entry in attrs {
                if entry.key == "ch" {
                    if let neume_dsl::ast::AttrValue::Integer(n) = &entry.value {
                        if (1..=16).contains(n) {
                            route.midi_channel = (n - 1) as u8;
                        }
                    }
                }
            }
            map.insert(name.clone(), route);
        }
    }
    map
}

fn collect_voice_buses(prog: &Program) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for stmt in &prog.statements {
        if let Stmt::VoiceDecl { name, bus, .. } = stmt {
            map.insert(name.clone(), bus.clone());
        }
    }
    map
}

fn resolve_route(bus_name: &str, registry: &HashMap<String, BusRoute>) -> BusRoute {
    if let Some(route) = registry.get(bus_name) {
        return route.clone();
    }
    // Undeclared bus: route to the built-in synth, picking the drum
    // channel automatically for percussion-flavoured names so the
    // zero-setup default sounds right for a `voice kick on drums = ...`
    // program with no explicit bus declaration.
    BusRoute {
        output: synth_output("", bus_name),
        midi_channel: synth_channel_for(bus_name, ""),
    }
}

fn default_synth_route() -> BusRoute {
    BusRoute {
        output: "synth:default".to_owned(),
        midi_channel: 0,
    }
}

fn synth_output(preset: &str, bus_name: &str) -> String {
    let resolved = if preset.is_empty() {
        if is_percussion_name(bus_name) {
            "drums"
        } else {
            "default"
        }
    } else {
        preset
    };
    format!("synth:{resolved}")
}

fn synth_channel_for(bus_name: &str, preset: &str) -> u8 {
    if preset.eq_ignore_ascii_case("drums")
        || preset.eq_ignore_ascii_case("kit")
        || is_percussion_name(bus_name)
    {
        9
    } else {
        0
    }
}

fn drum_channel_or_default(bus_name: &str) -> u8 {
    if is_percussion_name(bus_name) {
        9
    } else {
        0
    }
}

fn ceil_bar(ticks: Ticks) -> Ticks {
    let bars = (ticks + BAR - 1) / BAR;
    bars * BAR
}

fn is_percussion_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("drum") || lower.contains("kit") || lower.contains("perc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_voice_one_section_makes_one_clip() {
        let src = concat!(
            "@bpm 124\n",
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "section 'A' bars 0..16 voices [kick]\n",
        );
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        assert_eq!(s.track_count(), 1);
        assert_eq!(s.scene_count(), 1);
        assert!(s.clip(0, 0).is_some());
    }

    #[test]
    fn voices_all_places_clip_in_scene() {
        let src = concat!(
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "voice hat on drums = \"hh*8\"\n",
            "section 'main' bars 0..16 voices all\n",
        );
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        assert_eq!(s.track_count(), 2);
        assert_eq!(s.scene_count(), 1);
        assert!(s.clip(0, 0).is_some());
        assert!(s.clip(1, 0).is_some());
    }

    #[test]
    fn voice_without_section_gets_scene_zero() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        assert_eq!(s.track_count(), 1);
        assert!(s.clip(0, 0).is_some());
    }

    #[test]
    fn multiple_sections_become_scene_columns() {
        let src = concat!(
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "section 'A' bars 0..16 voices [kick]\n",
            "section 'B' bars 16..32 voices [kick]\n",
        );
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        assert_eq!(s.scene_count(), 2);
        assert!(s.clip(0, 0).is_some());
        assert!(s.clip(0, 1).is_some());
    }

    #[test]
    fn drums_bus_without_decl_routes_to_synth_channel_10() {
        let src = "voice kick on drums = \"bd ~ bd ~\"\n";
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        let t = &s.tracks[0];
        assert_eq!(t.output, "synth:drums");
        assert_eq!(t.midi_channel, 9);
    }

    #[test]
    fn melodic_bus_without_decl_routes_to_synth_channel_1() {
        let src = "voice lead on keys = \"60 62 64 65\"\n";
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        let t = &s.tracks[0];
        assert_eq!(t.output, "synth:default");
        assert_eq!(t.midi_channel, 0);
    }

    #[test]
    fn midi_bus_decl_routes_to_external_port() {
        let src = concat!(
            "bus drums : midi 'IAC'\n",
            "voice kick on drums = \"bd ~\"\n",
        );
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        let t = &s.tracks[0];
        assert_eq!(t.output, "midi:IAC");
        assert_eq!(t.midi_channel, 9);
    }

    #[test]
    fn ch_attribute_overrides_inferred_channel() {
        let src = concat!(
            "bus piano @ ch=3 : midi 'IAC'\n",
            "voice lead on piano = \"60 62 64 65\"\n",
        );
        let prog = neume_dsl::parse(src).unwrap();
        let s = from_program(&prog, "test").unwrap();
        let t = &s.tracks[0];
        assert_eq!(t.midi_channel, 2);
    }
}
