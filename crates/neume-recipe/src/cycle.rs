//! Realisation of descriptive rhythm recipes as executable cycle forms.

use neume_core::{CycleError, CycleForm, StrokeClass, Ticks};
use thiserror::Error;

/// Error raised while realising a rhythm recipe.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RhythmCycleError {
    /// No named recipe exists in the genre registry.
    #[error("unknown rhythm recipe `{0}`")]
    UnknownRecipe(String),
    /// The recipe has no finite pulse count.
    #[error("rhythm recipe `{0}` has no finite cycle length")]
    MissingCycleLength(String),
    /// The recipe's grouping does not sum to its advertised pulse count.
    #[error("rhythm recipe `{name}` groups sum to {grouped}, expected {declared}")]
    GroupingMismatch {
        /// Recipe name.
        name: String,
        /// Sum of the grouping.
        grouped: u32,
        /// Advertised cycle length.
        declared: u32,
    },
    /// The resulting core cycle was invalid.
    #[error(transparent)]
    InvalidCycle(#[from] CycleError),
}

/// Build an executable [`CycleForm`] from a named rhythm recipe.
///
/// Group onsets listed in `accent_pattern` become stressed, pulse zero
/// becomes the anchor, and a recipe's numeric `khali_at` parameter
/// labels the group containing that pulse as [`StrokeClass::Khali`].
///
/// # Errors
///
/// Returns [`RhythmCycleError`] when the recipe is unknown, has no
/// finite cycle length, carries an incoherent grouping, or cannot form
/// a valid core cycle.
pub fn cycle_form_from_rhythm_recipe(
    name: &str,
    pulse_ticks: Ticks,
) -> Result<CycleForm, RhythmCycleError> {
    let registry_name = match name {
        // The registry stores this tala under its structural aksak
        // identifier while its notes and public musical name are
        // Kopanitsa. Accept both without duplicating registry data.
        "kopanitsa" => "aksak_11_8",
        other => other,
    };
    let recipe = neume_genres::rhythm_recipe(registry_name)
        .ok_or_else(|| RhythmCycleError::UnknownRecipe(name.to_owned()))?;
    let declared = recipe
        .cycle_length
        .and_then(|length| u32::try_from(length).ok())
        .filter(|length| *length > 0)
        .ok_or_else(|| RhythmCycleError::MissingCycleLength(name.to_owned()))?;
    let groups: Vec<u32> = if recipe.grouping.is_empty() {
        vec![declared]
    } else {
        recipe
            .grouping
            .iter()
            .copied()
            .map(u32::try_from)
            .collect::<Result<_, _>>()
            .map_err(|_| RhythmCycleError::GroupingMismatch {
                name: name.to_owned(),
                grouped: 0,
                declared,
            })?
    };
    let grouped = groups
        .iter()
        .try_fold(0_u32, |sum, group| sum.checked_add(*group))
        .ok_or_else(|| RhythmCycleError::GroupingMismatch {
            name: name.to_owned(),
            grouped: u32::MAX,
            declared,
        })?;
    if grouped != declared {
        return Err(RhythmCycleError::GroupingMismatch {
            name: name.to_owned(),
            grouped,
            declared,
        });
    }

    // The parameter value type is intentionally owned by neume-features and is
    // not part of neume-recipe's dependency surface, so keep method lookup
    // inferred instead of naming the transitive serde_json type here.
    #[allow(clippy::redundant_closure_for_method_calls)]
    let anchor = recipe
        .parameters
        .get("sam")
        .and_then(|value| value.as_u64())
        .and_then(|phase| u32::try_from(phase).ok())
        .unwrap_or(0);
    #[allow(clippy::redundant_closure_for_method_calls)]
    let khali_at = recipe
        .parameters
        .get("khali_at")
        .and_then(|value| value.as_u64())
        .and_then(|phase| u32::try_from(phase).ok());
    let mut boundary = 0_u32;
    let labels = groups
        .iter()
        .map(|group| {
            let start = boundary;
            let end = start + *group;
            boundary = end;
            if start == anchor {
                StrokeClass::Anchor
            } else if khali_at.is_some_and(|khali| (start..end).contains(&khali)) {
                StrokeClass::Khali
            } else if recipe.accent_pattern.contains(&i64::from(start)) {
                StrokeClass::Stressed
            } else {
                StrokeClass::Unstressed
            }
        })
        .collect();

    CycleForm::new(pulse_ticks, groups, anchor, labels).map_err(Into::into)
}

/// Beat-unit denominator implied by a named rhythm recipe.
///
/// Named additive meters in the genre registry carry their notated
/// denominator in the recipe identifier (`aksak_11_8`, `aksak_7_8`,
/// and related entries). Grid recipes instead carry it in
/// `order.period_unit`: a sixteen-pulse `"sixteenth"` recipe occupies
/// one 4/4 bar, not sixteen quarter-note beats. Tala and other
/// matra-based cycles retain the quarter-note pulse convention.
///
/// # Errors
///
/// Returns [`RhythmCycleError::UnknownRecipe`] for an unknown name.
pub fn rhythm_recipe_beat_unit(name: &str) -> Result<u32, RhythmCycleError> {
    let registry_name = match name {
        "kopanitsa" => "aksak_11_8",
        other => other,
    };
    let recipe = neume_genres::rhythm_recipe(registry_name)
        .ok_or_else(|| RhythmCycleError::UnknownRecipe(name.to_owned()))?;
    let order_unit = recipe
        .order
        .period_unit
        .as_deref()
        .and_then(|unit| match unit {
            "whole" => Some(1),
            "half" => Some(2),
            "quarter" | "beat" | "matra" => Some(4),
            "eighth" => Some(8),
            "sixteenth" => Some(16),
            _ => None,
        });
    let beat_unit = order_unit
        .or_else(|| {
            registry_name
                .rsplit_once('_')
                .and_then(|(_, suffix)| suffix.parse::<u32>().ok())
                .filter(|unit| matches!(*unit, 1 | 2 | 4 | 8 | 16 | 32))
        })
        .or(match recipe.name.as_str() {
            "western_68" | "twelve_eight_blues" => Some(8),
            _ => None,
        })
        .unwrap_or(4);
    Ok(beat_unit)
}

/// Realise a named rhythm recipe at a project PPQ, including its
/// notated pulse denominator.
///
/// # Errors
///
/// Returns the same errors as [`cycle_form_from_rhythm_recipe`] and
/// [`rhythm_recipe_beat_unit`].
pub fn cycle_form_from_rhythm_recipe_at_ppq(
    name: &str,
    ppq: u32,
) -> Result<(CycleForm, u32), RhythmCycleError> {
    let beat_unit = rhythm_recipe_beat_unit(name)?;
    let pulse_ticks = Ticks::from(ppq)
        .checked_mul(4)
        .and_then(|ticks| ticks.checked_div(Ticks::from(beat_unit)))
        .ok_or(CycleError::CycleTicksOverflow)?;
    let cycle = cycle_form_from_rhythm_recipe(name, pulse_ticks)?;
    Ok((cycle, beat_unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{EIGHTH, QUARTER};

    #[test]
    fn teental_marks_third_group_khali() {
        let cycle = cycle_form_from_rhythm_recipe("hindustani_teental", QUARTER).unwrap();
        assert_eq!(cycle.groups(), &[4, 4, 4, 4]);
        assert_eq!(cycle.pulse_count(), 16);
        assert_eq!(cycle.group_labels()[2], StrokeClass::Khali);
    }

    #[test]
    fn adi_and_kopanitsa_preserve_recipe_grouping() {
        let adi = cycle_form_from_rhythm_recipe("carnatic_adi", QUARTER).unwrap();
        let kopanitsa = cycle_form_from_rhythm_recipe("kopanitsa", EIGHTH).unwrap();
        assert_eq!(adi.groups(), &[4, 2, 2]);
        assert_eq!(adi.cycle_ticks(), 8 * QUARTER);
        assert_eq!(kopanitsa.groups(), &[2, 2, 3, 2, 2]);
        assert_eq!(kopanitsa.pulse_count(), 11);
    }

    #[test]
    fn kopanitsa_ppq_realisation_is_eleven_eighths() {
        let (cycle, beat_unit) = cycle_form_from_rhythm_recipe_at_ppq("kopanitsa", 480).unwrap();
        assert_eq!(beat_unit, 8);
        assert_eq!(cycle.cycle_ticks(), 2_640);
    }

    #[test]
    fn grid_recipe_period_unit_controls_pulse_duration() {
        use neume_core::ticks::BAR;

        for name in ["four_on_floor", "son_clave_3_2", "son_clave_2_3"] {
            let (cycle, beat_unit) = cycle_form_from_rhythm_recipe_at_ppq(name, 480).unwrap();
            assert_eq!(beat_unit, 16, "{name}");
            assert_eq!(cycle.cycle_ticks(), BAR, "{name}");
        }

        let (tresillo, beat_unit) = cycle_form_from_rhythm_recipe_at_ppq("tresillo", 480).unwrap();
        assert_eq!(beat_unit, 8);
        assert_eq!(tresillo.cycle_ticks(), BAR);
    }
}
