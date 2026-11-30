//! Directed modal frames and their cultural recipe adapters.
//!
//! Frame degrees index the named `TuningTable` period. The registry therefore
//! records interval content rather than treating every tradition as a
//! twelve-semitone scale. Runtime consumers use [`ModalFrameView`] for exact
//! degree traversal and [`HarmonicContext`] for the workspace-wide harmonic
//! interface.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::LazyLock;

use neume_cat::instances::modal_frame::DirectedSubGis;
use neume_core::{HarmonicContext, MidiEvent, Pattern, Ticks};
use neume_pattern_transform::PatternTransformArg;
use neume_pattern_transform::interlock::ModalNeighborResolver;
use neume_pattern_transform::quantize::{
    ModalDirection, ModalFrameView, mode_walk, quantize, traverse_pitch,
};
use serde::{Deserialize, Serialize};

use crate::pitch_recipes::pitch_recipe;

/// Named structural role assigned to a tuning degree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DegreeRole {
    /// Principal degree and octave anchor.
    Tonic,
    /// Strong secondary pole.
    Dominant,
    /// Principal melodic degree in Hindustani raga.
    Vadi,
    /// Secondary melodic degree in Hindustani raga.
    Samvadi,
    /// Principal resting or focal degree in Arabic maqam.
    Shahed,
    /// Modulatory degree beginning an upper jins.
    Ghammaz,
    /// Additional cadence or repose degree.
    Resting,
}

/// Invalid modal-frame data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModalFrameError {
    /// The tuning registry name is not recognized by the frame layer.
    UnknownTuning {
        /// Unknown registry name.
        tuning: String,
    },
    /// One direction has no degrees.
    EmptyDirection {
        /// Empty direction.
        direction: &'static str,
    },
    /// A degree lies outside its tuning period.
    DegreeOutOfRange {
        /// Invalid degree.
        degree: u32,
        /// Number of degrees in the tuning period.
        degree_count: u32,
    },
    /// A hierarchy role refers to a degree absent from both directions.
    RoleOutsideFrame {
        /// Invalid role assignment.
        role: DegreeRole,
        /// Assigned degree.
        degree: u32,
    },
    /// A constituent-unit range is empty or outside the tuning period.
    InvalidUnit {
        /// Unit name.
        name: String,
        /// Invalid range.
        range: Range<u32>,
    },
}

impl core::fmt::Display for ModalFrameError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownTuning { tuning } => write!(formatter, "unknown tuning `{tuning}`"),
            Self::EmptyDirection { direction } => {
                write!(formatter, "modal {direction} must not be empty")
            }
            Self::DegreeOutOfRange {
                degree,
                degree_count,
            } => write!(
                formatter,
                "degree {degree} lies outside tuning range 0..{degree_count}"
            ),
            Self::RoleOutsideFrame { role, degree } => {
                write!(
                    formatter,
                    "{role:?} degree {degree} is absent from the frame"
                )
            }
            Self::InvalidUnit { name, range } => write!(
                formatter,
                "modal unit `{name}` has invalid range {}..{}",
                range.start, range.end
            ),
        }
    }
}

impl std::error::Error for ModalFrameError {}

/// A directed scale object with degree hierarchy and constituent units.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModalFrame {
    /// Stable registry and display name.
    pub name: String,
    /// `TuningTable` registry key whose degrees this frame indexes.
    pub tuning: String,
    /// Admissible degrees while the local line ascends.
    pub ascent: Vec<u32>,
    /// Admissible degrees while the local line descends.
    pub descent: Vec<u32>,
    /// Named structural degrees.
    pub roles: BTreeMap<DegreeRole, u32>,
    /// Named jins, anga, tetrachord, or comparable tuning-degree regions.
    pub units: Vec<(String, Range<u32>)>,
    /// Characteristic interval-move signatures such as pakad or seyir.
    pub characteristic: Vec<Vec<i32>>,
}

impl ModalFrame {
    /// Construct and validate a modal frame.
    ///
    /// # Errors
    ///
    /// Returns [`ModalFrameError`] when the tuning is unknown, a direction is
    /// empty, a degree or role is outside the frame, or a unit range is invalid.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        tuning: impl Into<String>,
        ascent: impl IntoIterator<Item = u32>,
        descent: impl IntoIterator<Item = u32>,
        roles: BTreeMap<DegreeRole, u32>,
        units: Vec<(String, Range<u32>)>,
        characteristic: Vec<Vec<i32>>,
    ) -> Result<Self, ModalFrameError> {
        let tuning = tuning.into();
        let degree_count =
            tuning_degree_count(&tuning).ok_or_else(|| ModalFrameError::UnknownTuning {
                tuning: tuning.clone(),
            })?;
        let ascent = canonical_degrees(ascent);
        let descent = canonical_degrees(descent);
        if ascent.is_empty() {
            return Err(ModalFrameError::EmptyDirection {
                direction: "ascent",
            });
        }
        if descent.is_empty() {
            return Err(ModalFrameError::EmptyDirection {
                direction: "descent",
            });
        }
        if let Some(degree) = ascent
            .iter()
            .chain(&descent)
            .copied()
            .find(|degree| *degree >= degree_count)
        {
            return Err(ModalFrameError::DegreeOutOfRange {
                degree,
                degree_count,
            });
        }
        let membership = ascent
            .iter()
            .chain(&descent)
            .copied()
            .collect::<BTreeSet<_>>();
        if let Some((&role, &degree)) = roles
            .iter()
            .find(|(_, degree)| !membership.contains(degree))
        {
            return Err(ModalFrameError::RoleOutsideFrame { role, degree });
        }
        if let Some((name, range)) = units
            .iter()
            .find(|(_, range)| range.start >= range.end || range.end > degree_count)
        {
            return Err(ModalFrameError::InvalidUnit {
                name: name.clone(),
                range: range.clone(),
            });
        }
        Ok(Self {
            name: name.into(),
            tuning,
            ascent,
            descent,
            roles,
            units,
            characteristic,
        })
    }

    /// Number of tuning degrees in one repeating period.
    #[must_use]
    pub fn degree_count(&self) -> u32 {
        tuning_degree_count(&self.tuning)
            .expect("ModalFrame construction validates its tuning registry key")
    }

    /// Degrees admitted in one melodic direction.
    #[must_use]
    pub fn degrees(&self, direction: ModalDirection) -> &[u32] {
        match direction {
            ModalDirection::Ascending => &self.ascent,
            ModalDirection::Descending => &self.descent,
        }
    }

    /// Degree assigned to a structural role.
    #[must_use]
    pub fn role_degree(&self, role: DegreeRole) -> Option<u32> {
        self.roles.get(&role).copied()
    }

    /// Constituent units containing a tuning degree.
    #[must_use]
    pub fn units_at(&self, degree: u32) -> Vec<&str> {
        let degree = degree % self.degree_count();
        self.units
            .iter()
            .filter(|(_, range)| range.contains(&degree))
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// Move a MIDI-shaped tuning key by signed modal degrees.
    #[must_use]
    pub fn neighbor(&self, pitch: u8, degree_steps: i32) -> u8 {
        let direction = if degree_steps < 0 {
            ModalDirection::Descending
        } else {
            ModalDirection::Ascending
        };
        traverse_pitch(pitch, degree_steps.unsigned_abs(), direction, self)
    }

    /// Quantize a pattern through the shared modal transform mechanism.
    #[must_use]
    pub fn quantize_pattern(&self, pattern: &Pattern<MidiEvent>) -> Pattern<MidiEvent> {
        quantize(pattern, self)
    }

    /// Produce a seeded degree-constrained walk through this frame.
    #[must_use]
    pub fn walk_pattern(
        &self,
        pattern: &Pattern<MidiEvent>,
        step: u32,
        seed: u64,
    ) -> Pattern<MidiEvent> {
        mode_walk(pattern, self, step, seed)
    }

    /// Encode the frame data appended by the scheduler to `quantize` and
    /// `mode_walk` calls after their frame symbol.
    #[must_use]
    pub fn transform_arguments(&self) -> Vec<PatternTransformArg> {
        vec![
            PatternTransformArg::UInt(self.degree_count()),
            PatternTransformArg::List(
                self.ascent
                    .iter()
                    .copied()
                    .map(PatternTransformArg::UInt)
                    .collect(),
            ),
            PatternTransformArg::List(
                self.descent
                    .iter()
                    .copied()
                    .map(PatternTransformArg::UInt)
                    .collect(),
            ),
        ]
    }

    /// Certify this frame's ambient GIS and structural octave closure.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic if Panproto finds an ambient GIS violation.
    pub fn certify(&self) -> Result<(), String> {
        match self.degree_count() {
            5 => certify_as::<5>(self),
            7 => certify_as::<7>(self),
            12 => certify_as::<12>(self),
            19 => certify_as::<19>(self),
            22 => certify_as::<22>(self),
            24 => certify_as::<24>(self),
            53 => certify_as::<53>(self),
            degree_count => Err(format!(
                "{} uses unsupported certified degree count {degree_count}",
                self.name
            )),
        }
    }
}

impl ModalFrameView for ModalFrame {
    fn frame_name(&self) -> &str {
        &self.name
    }

    fn degree_count(&self) -> u32 {
        self.degree_count()
    }

    fn ascent_degrees(&self) -> &[u32] {
        &self.ascent
    }

    fn descent_degrees(&self) -> &[u32] {
        &self.descent
    }
}

impl ModalNeighborResolver for ModalFrame {
    fn neighbor(&self, pitch: u8, degree_steps: i32) -> u8 {
        self.neighbor(pitch, degree_steps)
    }
}

impl HarmonicContext for ModalFrame {
    fn name(&self) -> &str {
        &self.name
    }

    fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
        let degree_count = self.degree_count();
        let mut pitch_classes = self
            .ascent
            .iter()
            .chain(&self.descent)
            .map(|degree| ((degree * 12 + degree_count / 2) / degree_count) as u8 % 12)
            .collect::<Vec<_>>();
        pitch_classes.sort_unstable();
        pitch_classes.dedup();
        pitch_classes
    }

    fn root_at(&self, _tick: Ticks) -> u8 {
        let tonic = self.role_degree(DegreeRole::Tonic).unwrap_or(0);
        ((tonic * 12 + self.degree_count() / 2) / self.degree_count()) as u8 % 12
    }

    fn realize(&self, _tick: Ticks, octave_low: i32, octave_high: i32) -> Vec<u8> {
        let low = octave_low.saturating_mul(self.degree_count() as i32);
        let high = octave_high
            .saturating_add(1)
            .saturating_mul(self.degree_count() as i32);
        let membership = self
            .ascent
            .iter()
            .chain(&self.descent)
            .copied()
            .collect::<BTreeSet<_>>();
        (low.max(0)..high.min(128))
            .filter(|pitch| membership.contains(&((*pitch as u32) % self.degree_count())))
            .map(|pitch| pitch as u8)
            .collect()
    }
}

fn certify_as<const N: u32>(frame: &ModalFrame) -> Result<(), String> {
    DirectedSubGis::<N>::new(frame.ascent.clone(), frame.descent.clone())
        .map_err(|error| error.to_string())?
        .certify(&frame.name)
}

fn canonical_degrees(degrees: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut degrees = degrees.into_iter().collect::<Vec<_>>();
    degrees.sort_unstable();
    degrees.dedup();
    degrees
}

/// Resolve the number of degrees supplied by a built-in tuning table.
#[must_use]
pub fn tuning_degree_count(tuning: &str) -> Option<u32> {
    match tuning {
        "12tet" | "12edo" => Some(12),
        "19edo" => Some(19),
        "22edo" | "sruti_22" => Some(22),
        "24edo" | "maqam_24edo" | "dastgah_microtonal" => Some(24),
        "53edo" | "makam_53edo" => Some(53),
        "slendro" => Some(5),
        "pelog" | "ji_3_limit" | "ji_5_limit" => Some(7),
        _ => None,
    }
}

/// Named bridge from a descriptive pitch recipe to its default modal frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModalRecipeAdapter {
    /// Key in `PITCH_RECIPES`.
    pub recipe: &'static str,
    /// Default key in [`MODAL_FRAMES`].
    pub frame: &'static str,
}

/// Recipe defaults consumed by genre activation and schedule resolution.
pub const MODAL_RECIPE_ADAPTERS: &[ModalRecipeAdapter] = &[
    ModalRecipeAdapter {
        recipe: "diatonic_major",
        frame: "ionian",
    },
    ModalRecipeAdapter {
        recipe: "diatonic_minor",
        frame: "aeolian",
    },
    ModalRecipeAdapter {
        recipe: "dorian",
        frame: "dorian",
    },
    ModalRecipeAdapter {
        recipe: "phrygian",
        frame: "phrygian",
    },
    ModalRecipeAdapter {
        recipe: "phrygian_dominant",
        frame: "freygish",
    },
    ModalRecipeAdapter {
        recipe: "maqam_24edo",
        frame: "rast",
    },
    ModalRecipeAdapter {
        recipe: "sruti_22",
        frame: "yaman",
    },
    ModalRecipeAdapter {
        recipe: "chinese_gongdiao",
        frame: "gong",
    },
];

/// Resolve a pitch recipe to its default modal frame.
#[must_use]
pub fn modal_frame_for_recipe(recipe: &str) -> Option<&'static ModalFrame> {
    pitch_recipe(recipe)?;
    let adapter = MODAL_RECIPE_ADAPTERS
        .iter()
        .find(|adapter| adapter.recipe == recipe)?;
    modal_frame(adapter.frame)
}

/// All directed modal frames.
pub static MODAL_FRAMES: LazyLock<HashMap<&'static str, ModalFrame>> = LazyLock::new(|| {
    let mut frames = HashMap::new();

    insert_frame(
        &mut frames,
        frame(
            "yaman",
            "sruti_22",
            &[0, 4, 7, 11, 13, 17, 20],
            &[0, 4, 7, 11, 13, 17, 20],
            roles(&[
                (DegreeRole::Tonic, 0),
                (DegreeRole::Vadi, 11),
                (DegreeRole::Samvadi, 20),
                (DegreeRole::Dominant, 13),
            ]),
            indian_units(),
            vec![vec![7, 4, -4, -7], vec![4, 3, 4, 2]],
        ),
    );
    insert_frame(
        &mut frames,
        frame(
            "bhairav",
            "sruti_22",
            &[0, 2, 7, 9, 13, 15, 20],
            &[0, 2, 7, 9, 13, 15, 20],
            roles(&[
                (DegreeRole::Tonic, 0),
                (DegreeRole::Vadi, 9),
                (DegreeRole::Samvadi, 15),
                (DegreeRole::Dominant, 13),
            ]),
            indian_units(),
            vec![vec![2, 5, 2, 4], vec![-2, -5, -2]],
        ),
    );
    insert_frame(
        &mut frames,
        frame(
            "sankarabharanam",
            "sruti_22",
            &[0, 4, 7, 9, 13, 17, 20],
            &[0, 4, 7, 9, 13, 17, 20],
            roles(&[
                (DegreeRole::Tonic, 0),
                (DegreeRole::Dominant, 13),
                (DegreeRole::Resting, 7),
            ]),
            indian_units(),
            vec![vec![4, 3, 2, 4, 4, 3]],
        ),
    );

    for specification in [
        (
            "rast",
            vec![0, 4, 7, 10, 14, 18, 21],
            vec![0, 4, 7, 10, 14, 18, 21],
            14,
        ),
        (
            "bayati",
            vec![0, 3, 6, 10, 14, 16, 20],
            vec![0, 3, 6, 10, 14, 16, 20],
            10,
        ),
        (
            "hijaz",
            vec![0, 2, 8, 10, 14, 16, 22],
            vec![0, 2, 8, 10, 14, 16, 22],
            10,
        ),
        (
            "saba",
            vec![0, 3, 6, 8, 14, 16, 20],
            vec![0, 3, 6, 8, 13, 16, 20],
            8,
        ),
    ] {
        let (name, ascent, descent, ghammaz) = specification;
        insert_frame(
            &mut frames,
            frame(
                name,
                "maqam_24edo",
                &ascent,
                &descent,
                roles(&[
                    (DegreeRole::Tonic, 0),
                    (DegreeRole::Shahed, 0),
                    (DegreeRole::Ghammaz, ghammaz),
                    (DegreeRole::Resting, ascent[3]),
                ]),
                vec![
                    ("lower_jins".to_owned(), 0..12),
                    ("upper_jins".to_owned(), 12..24),
                ],
                vec![interval_signature(&ascent)],
            ),
        );
    }

    for (name, degrees) in [
        ("tizita", vec![0, 2, 4, 7, 9]),
        ("bati", vec![0, 4, 5, 7, 11]),
        ("ambassel", vec![0, 1, 5, 7, 8]),
        ("anchihoye", vec![0, 1, 5, 6, 9]),
    ] {
        insert_frame(
            &mut frames,
            frame(
                name,
                "12tet",
                &degrees,
                &degrees,
                roles(&[
                    (DegreeRole::Tonic, 0),
                    (DegreeRole::Dominant, degrees[3]),
                    (DegreeRole::Resting, degrees[2]),
                ]),
                vec![("kinit".to_owned(), 0..12)],
                vec![interval_signature(&degrees)],
            ),
        );
    }

    for (name, degrees) in [
        ("gong", vec![0, 2, 4, 7, 9]),
        ("shang", vec![0, 2, 5, 7, 10]),
        ("jue", vec![0, 3, 5, 8, 10]),
        ("zhi", vec![0, 2, 5, 7, 9]),
        ("yu", vec![0, 3, 5, 7, 10]),
    ] {
        insert_frame(
            &mut frames,
            frame(
                name,
                "12tet",
                &degrees,
                &degrees,
                roles(&[(DegreeRole::Tonic, 0), (DegreeRole::Dominant, degrees[3])]),
                vec![("gongdiao".to_owned(), 0..12)],
                vec![interval_signature(&degrees)],
            ),
        );
    }

    for (name, degrees, characteristic_degree) in [
        ("ionian", vec![0, 2, 4, 5, 7, 9, 11], 4),
        ("dorian", vec![0, 2, 3, 5, 7, 9, 10], 9),
        ("phrygian", vec![0, 1, 3, 5, 7, 8, 10], 1),
        ("lydian", vec![0, 2, 4, 6, 7, 9, 11], 6),
        ("mixolydian", vec![0, 2, 4, 5, 7, 9, 10], 10),
        ("aeolian", vec![0, 2, 3, 5, 7, 8, 10], 8),
        ("locrian", vec![0, 1, 3, 5, 6, 8, 10], 6),
        ("freygish", vec![0, 1, 4, 5, 7, 8, 10], 4),
    ] {
        insert_frame(
            &mut frames,
            frame(
                name,
                "12tet",
                &degrees,
                &degrees,
                roles(&[
                    (DegreeRole::Tonic, 0),
                    (DegreeRole::Dominant, degrees[4]),
                    (DegreeRole::Resting, characteristic_degree),
                ]),
                vec![
                    ("lower_tetrachord".to_owned(), 0..6),
                    ("upper_tetrachord".to_owned(), 6..12),
                ],
                vec![interval_signature(&degrees)],
            ),
        );
    }

    frames
});

/// Look up a modal frame by registry name.
#[must_use]
pub fn modal_frame(name: &str) -> Option<&'static ModalFrame> {
    MODAL_FRAMES.get(name)
}

fn frame(
    name: &'static str,
    tuning: &'static str,
    ascent: &[u32],
    descent: &[u32],
    roles: BTreeMap<DegreeRole, u32>,
    units: Vec<(String, Range<u32>)>,
    characteristic: Vec<Vec<i32>>,
) -> ModalFrame {
    ModalFrame::new(
        name,
        tuning,
        ascent.iter().copied(),
        descent.iter().copied(),
        roles,
        units,
        characteristic,
    )
    .unwrap_or_else(|error| panic!("invalid built-in modal frame `{name}`: {error}"))
}

fn roles(entries: &[(DegreeRole, u32)]) -> BTreeMap<DegreeRole, u32> {
    entries.iter().copied().collect()
}

fn indian_units() -> Vec<(String, Range<u32>)> {
    vec![
        ("purvanga".to_owned(), 0..11),
        ("uttaranga".to_owned(), 11..22),
    ]
}

fn interval_signature(degrees: &[u32]) -> Vec<i32> {
    degrees
        .windows(2)
        .map(|window| window[1] as i32 - window[0] as i32)
        .collect()
}

fn insert_frame(registry: &mut HashMap<&'static str, ModalFrame>, frame: ModalFrame) {
    let key: &'static str = Box::leak(frame.name.clone().into_boxed_str());
    let previous = registry.insert(key, frame);
    assert!(
        previous.is_none(),
        "duplicate modal-frame registry key `{key}`"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    fn event(tick: i64, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 120, pitch, 100, 0).unwrap()
    }

    #[test]
    fn registry_spans_traditions_and_tunings() {
        assert!(MODAL_FRAMES.len() >= 10);
        for required in [
            "yaman",
            "bhairav",
            "sankarabharanam",
            "rast",
            "bayati",
            "hijaz",
            "saba",
            "tizita",
            "bati",
            "ambassel",
            "anchihoye",
            "gong",
            "shang",
            "jue",
            "zhi",
            "yu",
            "ionian",
            "dorian",
            "phrygian",
            "lydian",
            "mixolydian",
            "aeolian",
            "locrian",
            "freygish",
        ] {
            assert!(
                modal_frame(required).is_some(),
                "missing frame `{required}`"
            );
        }
        let tunings = MODAL_FRAMES
            .values()
            .map(|frame| frame.tuning.as_str())
            .collect::<BTreeSet<_>>();
        assert!(tunings.len() >= 3);
    }

    #[test]
    fn every_seeded_frame_is_bounded_and_panproto_certified() {
        for frame in MODAL_FRAMES.values() {
            let degree_count = frame.degree_count();
            assert!(
                frame
                    .ascent
                    .iter()
                    .chain(&frame.descent)
                    .all(|degree| *degree < degree_count),
                "{} contains an out-of-tuning degree",
                frame.name
            );
            frame.certify().unwrap();
        }
    }

    #[test]
    fn yaman_quantization_stays_in_frame() {
        let frame = modal_frame("yaman").unwrap();
        let source = Pattern::from_events(
            (0..22).map(|index| event(i64::from(index) * 120, 44 + index as u8)),
            "chromatic",
        );
        let result = frame.quantize_pattern(&source);
        assert!(result.events().iter().all(|event| {
            let degree = u32::from(event.pitch()) % frame.degree_count();
            frame.ascent.contains(&degree) || frame.descent.contains(&degree)
        }));
    }

    #[test]
    fn frame_realizes_through_harmonic_context_without_losing_microtonal_degrees() {
        let frame = modal_frame("rast").unwrap();
        let realized = HarmonicContext::realize(frame, 0, 0, 1);
        assert_eq!(
            realized.iter().copied().map(u32::from).collect::<Vec<_>>(),
            vec![0, 4, 7, 10, 14, 18, 21, 24, 28, 31, 34, 38, 42, 45]
        );
    }

    #[test]
    fn recipe_adapter_resolves_existing_recipe_data() {
        assert_eq!(
            modal_frame_for_recipe("dorian").map(|frame| frame.name.as_str()),
            Some("dorian")
        );
        assert_eq!(
            modal_frame_for_recipe("maqam_24edo").map(|frame| frame.tuning.as_str()),
            Some("maqam_24edo")
        );
        assert!(modal_frame_for_recipe("not_a_recipe").is_none());
    }

    #[test]
    fn modal_frame_drives_existing_interlock_neighbor_seam() {
        let dorian = modal_frame("dorian").unwrap();
        assert_eq!(ModalNeighborResolver::neighbor(dorian, 64, 1), 65);
        assert_eq!(ModalNeighborResolver::neighbor(dorian, 64, -1), 62);
    }

    #[test]
    fn rast_ghammaz_is_fifth_degree_and_starts_upper_jins() {
        let rast = modal_frame("rast").unwrap();
        let ghammaz = rast.role_degree(DegreeRole::Ghammaz).unwrap();
        assert_eq!(ghammaz, 14);
        assert_eq!(ghammaz, rast.ascent[4]);
        assert_eq!(rast.units_at(10), vec!["lower_jins"]);
        assert_eq!(rast.units_at(ghammaz), vec!["upper_jins"]);
    }
}
