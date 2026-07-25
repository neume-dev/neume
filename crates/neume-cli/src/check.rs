//! `neume check FILE.neu` multi-voice constraint diagnostics.

use std::fmt::Write as _;
use std::path::PathBuf;

use clap::Args;
use neume_constraint::{Violation, ViolationKind};

use crate::CliError;

/// Arguments for checking a scheduled composition.
#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Named rule set from the neume-genres registry.
    #[arg(long, alias = "rule-set", default_value = "fux_species")]
    pub rules: String,
}

/// Schedule a source file and report stable, ordered violations.
pub fn run(args: &CheckArgs) -> Result<(), CliError> {
    let loaded = crate::source::load_program(&args.file)?;
    let schedule = crate::source::render_schedule(&loaded.program, &loaded.source, &loaded.path)?;
    let rule_set = neume_genres::rule_set(&args.rules).ok_or_else(|| {
        CliError::Usage(format!(
            "unknown rule set `{}`; available: {}",
            args.rules,
            neume_genres::list_rule_sets().join(", ")
        ))
    })?;
    let violations = rule_set.check(&schedule.voices);
    print!(
        "{}",
        report(rule_set.name.as_str(), schedule.voices.len(), &violations)
    );
    if violations.is_empty() {
        Ok(())
    } else {
        Err(CliError::SilentExit(1))
    }
}

/// Render checker output independently of terminal I/O.
#[must_use]
pub fn report(rule_set: &str, voice_count: usize, violations: &[Violation]) -> String {
    let mut output = String::new();
    if violations.is_empty() {
        let _ = writeln!(
            output,
            "check: clean rules={rule_set} voices={voice_count} violations=0"
        );
        return output;
    }

    let _ = writeln!(
        output,
        "check: failed rules={rule_set} voices={voice_count} violations={}",
        violations.len()
    );
    for violation in violations {
        let voices = violation
            .voices
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = writeln!(
            output,
            "violation tick={} voices={} rule={} kind={}",
            violation.tick,
            voices,
            violation.rule_index,
            kind_label(&violation.kind)
        );
    }
    output
}

fn kind_label(kind: &ViolationKind) -> String {
    match kind {
        ViolationKind::Parallel {
            interval_pc,
            motion,
        } => format!("parallel(interval_pc={interval_pc},motion={motion:?})").to_lowercase(),
        ViolationKind::Hidden {
            interval_pc,
            motion,
        } => format!("hidden(interval_pc={interval_pc},motion={motion:?})").to_lowercase(),
        ViolationKind::Leap {
            semitones,
            resolution_required,
        } => format!("leap(semitones={semitones},resolution_required={resolution_required})"),
        ViolationKind::Range { pitch, lo, hi } => {
            format!("range(pitch={pitch},lo={lo},hi={hi})")
        }
        ViolationKind::Spacing { semitones, max } => {
            format!("spacing(semitones={semitones},max={max})")
        }
        ViolationKind::Displacement {
            distance,
            bound,
            metric,
        } => format!(
            "displacement(distance={distance:.3},bound={bound:.3},metric={:?})",
            metric.kind
        )
        .to_lowercase(),
        ViolationKind::Crossing => "crossing".to_owned(),
        ViolationKind::SimultaneousOnsets => "simultaneous_onsets".to_owned(),
        ViolationKind::UnpreparedDissonance {
            interval_pc,
            window,
        } => format!("unprepared_dissonance(interval_pc={interval_pc},window={window})"),
    }
}

#[cfg(test)]
mod tests {
    use neume_constraint::{Violation, ViolationKind, VoiceId};

    use super::*;

    #[test]
    fn report_is_stable_for_clean_and_failing_results() {
        assert_eq!(
            report("fux_species", 2, &[]),
            "check: clean rules=fux_species voices=2 violations=0\n"
        );
        let violation = Violation {
            rule_set: "fux_species".to_owned(),
            rule_index: 0,
            tick: 480,
            voices: vec![VoiceId::from("lower"), VoiceId::from("upper")],
            kind: ViolationKind::Parallel {
                interval_pc: 7,
                motion: neume_constraint::classify_motion((48, 55), (50, 57)),
            },
        };
        assert_eq!(
            report("fux_species", 2, &[violation]),
            "check: failed rules=fux_species voices=2 violations=1\n\
             violation tick=480 voices=lower,upper rule=0 kind=parallel(interval_pc=7,motion=parallel)\n"
        );
    }
}
