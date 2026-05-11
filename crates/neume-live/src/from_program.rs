//! Convert a parsed `neume_dsl::Program` into a Session.
//!
//! The mapping is:
//!
//! - Every `voice <name> on <bus> = mini_string` becomes a MIDI
//!   track named `<name>` with one MIDI clip in scene 0 (or the
//!   scene named after the first section that references the
//!   voice).
//! - Every `section "<id>" ...` becomes a scene named `<id>`.
//! - Voices referenced by a section but not declared yet get an
//!   empty track row.

use std::collections::HashMap;

use neume_core::ticks::BAR;
use neume_dsl::ast::SectionVoices;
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

/// Build a `Session` from a parsed `Program`. Voices' scheduled
/// patterns become MIDI clips; sections become scenes.
pub fn from_program(prog: &Program, name: &str) -> Result<Session, FromProgramError> {
    let sched: Schedule = schedule(prog)?;
    let mut session = Session::new(name);

    // 1. Add a track per scheduled voice, in source order.
    let mut track_index_by_voice: HashMap<String, usize> = HashMap::new();
    for voice_name in sched.voices.keys() {
        let idx = session.add_track(Track::midi(voice_name, 0));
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
    // If there were no sections, give every voice scene 0.
    if session.scene_count() == 0 && session.track_count() > 0 {
        session.add_scene("A");
    }

    // 3. For each voice, drop the scheduled Pattern into every scene
    //    whose section names it (or scene 0 if no section names it).
    for (voice_name, pattern) in &sched.voices {
        let track_idx = match track_index_by_voice.get(voice_name) {
            Some(i) => *i,
            None => continue,
        };
        // Sections this voice is named in.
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
                loop_ticks: BAR,
            };
            session.set_clip(track_idx, scene_idx, clip);
        }
    }

    // 4. Also surface every declared voice (even if it didn't reach
    //    the schedule because its body wasn't a mini string) as an
    //    empty track so the user can attach a clip later.
    for stmt in &prog.statements {
        if let Stmt::VoiceDecl { name, .. } = stmt {
            if !track_index_by_voice.contains_key(name) {
                let idx = session.add_track(Track::midi(name, session.scene_count()));
                track_index_by_voice.insert(name.clone(), idx);
            }
        }
    }

    Ok(session)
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
        // No section -> we synthesize scene A.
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
}
