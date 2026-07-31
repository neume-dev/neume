//! Public structural package for SATB and species-counterpoint plans.

use std::collections::BTreeMap;

use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentParameter,
    ComponentRequest, Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility,
    ModelingLimit, ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview,
    PackageValue, PackageVersion, ParameterValueKind, Provenance, SourceReference, StableKey,
    TerminologyNote, Vocabulary,
};

use crate::counterpoint::{
    CounterpointHarmony, CounterpointPlan, CounterpointSpec, CounterpointTradition,
    ManualVoiceAnchor, SatbRanges, SatbVoice, VoiceRange,
};

/// Canonical counterpoint package identity.
pub const COUNTERPOINT_PACKAGE_ID: &str = "org.neume.traditions.counterpoint";
/// Current prerelease counterpoint package version.
pub const COUNTERPOINT_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);
/// Package sort containing a complete finite SATB realization plan.
pub const COUNTERPOINT_PLAN_SORT: &str = "neume.counterpoint.sort.plan";

const FRAME_SORT: &str = "neume.counterpoint.sort.frame";
const ANCHOR_SORT: &str = "neume.counterpoint.sort.anchor";
const RANGES_SORT: &str = "neume.counterpoint.sort.ranges";
const EVENTS_SORT: &str = "neume.counterpoint.sort.satb_events";
const TEXT_SORT: &str = "neume.counterpoint.sort.text";
const FRAME: &str = "neume.counterpoint.constructor.frame";
const INFERABLE_FRAME: &str = "neume.counterpoint.constructor.inferable_frame";
const RANGES: &str = "neume.counterpoint.constructor.ranges";
const ANCHOR: &str = "neume.counterpoint.constructor.anchor";
const PLAN: &str = "neume.counterpoint.constructor.satb_plan";
const TRANSPOSE: &str = "neume.counterpoint.transform.transpose";
const REALIZE: &str = "neume.counterpoint.realizer.satb";
const CHORALE: &str = "neume.counterpoint.constraint.chorale";
const FUX: &str = "neume.counterpoint.constraint.fux";
const MOTION: &str = "neume.counterpoint.policy.global_motion";
const EMIT: &str = "neume.counterpoint.notation.emit";
const DIAGNOSE: &str = "neume.counterpoint.diagnostic.plan";

/// Invalid package identity, invocation, or package-value encoding.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CounterpointPackageError {
    /// A stable package identity was invalid.
    #[error("invalid counterpoint package identity: {0}")]
    Identity(String),
    /// A package value did not encode a valid plan.
    #[error("invalid counterpoint package value: {0}")]
    Wire(String),
    /// The typed plan rejected the decoded data.
    #[error("invalid counterpoint plan: {0}")]
    Plan(String),
}

/// Build the public package contract.
pub fn counterpoint_package_contract() -> Result<PackageContract, CounterpointPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(COUNTERPOINT_PACKAGE_ID).map_err(identity)?,
        COUNTERPOINT_PACKAGE_VERSION,
        "Finite four-voice counterpoint plans with explicit authorship, rule families, global search, and provenance.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (FRAME_SORT, "One prescribed or inferable harmonic frame."),
            (
                ANCHOR_SORT,
                "One authored pitch attached to a stable SATB voice.",
            ),
            (RANGES_SORT, "Four explicit inclusive voice ranges."),
            (
                COUNTERPOINT_PLAN_SORT,
                "A finite frame sequence, authorship map, rule family, and search policy.",
            ),
            (
                EVENTS_SORT,
                "Four-channel event materialization retaining SATB identity.",
            ),
            (TEXT_SORT, "Human-readable counterpoint package notation."),
        ]
        .into_iter()
        .map(|(sort, description)| {
            Ok(ObjectSort {
                key: key(sort)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, CounterpointPackageError>>()?,
    };
    contract.constructors.extend([
        component(
            FRAME,
            ComponentKind::Constructor,
            None,
            FRAME_SORT,
            "Construct a prescribed pitch-class frame from a nonempty integer list.",
        )?,
        component(
            INFERABLE_FRAME,
            ComponentKind::Constructor,
            None,
            FRAME_SORT,
            "Construct a frame whose selected voices determine its pitch classes.",
        )?,
        component(
            RANGES,
            ComponentKind::Constructor,
            None,
            RANGES_SORT,
            "Construct explicit bass, tenor, alto, and soprano ranges.",
        )?,
        component(
            ANCHOR,
            ComponentKind::Constructor,
            None,
            ANCHOR_SORT,
            "Attach one authored MIDI pitch to a voice and frame position.",
        )?,
        component(
            PLAN,
            ComponentKind::Constructor,
            Some(FRAME_SORT),
            COUNTERPOINT_PLAN_SORT,
            "Construct a globally realized SATB plan from frames, ranges, anchors, and a named rule family.",
        )?
        .with_parameters(vec![
            optional("ranges", ParameterValueKind::Sort(key(RANGES_SORT)?), "Four voice ranges.")?,
            optional(
                "anchors",
                ParameterValueKind::Sort(key(ANCHOR_SORT)?),
                "Authored voice pitches.",
            )?,
            optional("rules", ParameterValueKind::Text, "chorale or fux.")?,
            optional(
                "palette",
                ParameterValueKind::Integer,
                "Pitch classes admitted by inferable frames.",
            )?,
            optional(
                "motion_weight",
                ParameterValueKind::Integer,
                "Exact global displacement weight.",
            )?,
            optional(
                "maximum_candidates",
                ParameterValueKind::Integer,
                "Finite per-layer candidate bound.",
            )?,
        ]),
    ]);
    contract.typed_transforms.push(
        component(
            TRANSPOSE,
            ComponentKind::TypedTransform,
            Some(COUNTERPOINT_PLAN_SORT),
            COUNTERPOINT_PLAN_SORT,
            "Transpose frames, ranges, palette, and authored anchors together.",
        )?
        .with_parameters(vec![ComponentParameter::required(
            key("semitones")?,
            ParameterValueKind::Integer,
            "Signed chromatic transposition.",
        )]),
    );
    contract.constraints.extend([
        component(
            CHORALE,
            ComponentKind::Constraint,
            Some(COUNTERPOINT_PLAN_SORT),
            COUNTERPOINT_PLAN_SORT,
            "Select the registered homophonic SATB voice-leading rules.",
        )?,
        component(
            FUX,
            ComponentKind::Constraint,
            Some(COUNTERPOINT_PLAN_SORT),
            COUNTERPOINT_PLAN_SORT,
            "Select the registered species-counterpoint rule family.",
        )?,
    ]);
    contract.policies.push(component(
        MOTION,
        ComponentKind::Policy,
        Some(COUNTERPOINT_PLAN_SORT),
        COUNTERPOINT_PLAN_SORT,
        "Rank legal paths by exact whole-progression voice displacement.",
    )?);
    contract.realizers.push(component(
        REALIZE,
        ComponentKind::Realizer,
        Some(COUNTERPOINT_PLAN_SORT),
        EVENTS_SORT,
        "Run the existing bounded global SATB realizer and four-voice materializer.",
    )?);
    contract.notation.push(component(
        EMIT,
        ComponentKind::Notation,
        Some(COUNTERPOINT_PLAN_SORT),
        TEXT_SORT,
        "Emit a stable summary of a typed counterpoint plan.",
    )?);
    contract.diagnostics.push(component(
        DIAGNOSE,
        ComponentKind::Diagnostic,
        Some(COUNTERPOINT_PLAN_SORT),
        TEXT_SORT,
        "Validate and summarize a counterpoint plan value.",
    )?);
    contract.provenance = Provenance {
        authors: vec!["The Neume contributors".to_owned()],
        attribution: vec![
            "Western SATB pedagogy and species counterpoint are modeled as explicit opt-in package contracts, not universal musical rules.".to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.counterpoint.source.open_music_theory")?,
                citation: "Open Music Theory, Chords in SATB Style.".to_owned(),
                locator: Some("https://viva.pressbooks.pub/openmusictheory/chapter/chords-in-satb-style/".to_owned()),
            },
            SourceReference {
                key: key("neume.counterpoint.source.fux_1725")?,
                citation: "Johann Joseph Fux, Gradus ad Parnassum (1725).".to_owned(),
                locator: Some("https://imslp.org/wiki/Gradus_ad_Parnassum_(Fux,_Johann_Joseph)".to_owned()),
            },
        ],
    };
    contract.documentation = Documentation {
        overview: "Author frames and stable voice anchors, select a named rule family, then realize the whole path before materialization.".to_owned(),
        tutorials: vec!["book/src/tutorials/18-satb-counterpoint/index.md".to_owned()],
        reference: vec!["crates/neume-genres/src/counterpoint.rs".to_owned()],
    };
    contract.modeling_limits = vec![ModelingLimit {
        key: key("neume.counterpoint.limit.satb_pedagogy")?,
        description: "Passing the registered rules does not establish historical authenticity, singability, textual prosody, or stylistic completeness.".to_owned(),
    }];
    contract.review = Some(PackageReview {
        model_scope: "The finite four-voice SATB and species-counterpoint teaching constraints, explicit authorship anchors, bounded search, and MIDI materialization declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "SATB".to_owned(),
                usage: "Four stable software voice identities and explicit ranges in this pedagogical package, not a universal vocal or ensemble arrangement.".to_owned(),
            },
            TerminologyNote {
                term: "species counterpoint".to_owned(),
                usage: "The package's opt-in rule family derived from the cited pedagogical source; rule satisfaction does not establish historical or stylistic authenticity.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct singer, teacher, scholar, or practitioner consultation is represented by this review. The model is bounded to cited pedagogical sources, executable fixtures, and explicit limitations.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-genres/tests/counterpoint_realization.rs".to_owned(),
            "book/src/tutorials/18-satb-counterpoint/index.md".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep pedagogical rules, terminology, attribution, model limits, authorship behavior, and executable witnesses aligned; evaluate corrections; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, constraints, and executable witnesses together after review under PACKAGE_REVIEW.md.".to_owned(),
        removal: "Remove the package from the bundled assembly when material harm, unsupported claims, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

/// Build the complete public component implementation.
pub fn counterpoint_package_definition() -> Result<PackageDefinition, CounterpointPackageError> {
    Ok(PackageDefinition::new(counterpoint_package_contract()?)
        .with_component(FrameComponent)
        .with_component(InferableFrameComponent)
        .with_component(RangesComponent)
        .with_component(AnchorComponent)
        .with_component(PlanComponent)
        .with_component(TransposeComponent)
        .with_component(PassthroughComponent(CHORALE))
        .with_component(PassthroughComponent(FUX))
        .with_component(PassthroughComponent(MOTION))
        .with_component(PassthroughComponent(REALIZE))
        .with_component(EmitComponent(EMIT))
        .with_component(EmitComponent(DIAGNOSE)))
}

/// Encode a complete plan without lowering it to events.
#[must_use]
pub fn encode_counterpoint_plan(plan: &CounterpointPlan) -> PackageValue {
    let spec = plan.spec();
    record([
        (
            "frames",
            PackageValue::List(plan.frames().iter().map(encode_frame).collect()),
        ),
        ("ranges", encode_ranges(spec.ranges)),
        (
            "anchors",
            PackageValue::List(
                spec.anchors
                    .iter()
                    .map(|anchor| encode_anchor(*anchor))
                    .collect(),
            ),
        ),
        (
            "rules",
            PackageValue::Text(
                match spec.tradition {
                    CounterpointTradition::ChoraleVoiceLeading => "chorale",
                    CounterpointTradition::FuxSpecies => "fux",
                }
                .to_owned(),
            ),
        ),
        (
            "palette",
            PackageValue::List(
                spec.inference_palette
                    .iter()
                    .map(|pitch| PackageValue::Integer(i64::from(*pitch)))
                    .collect(),
            ),
        ),
        (
            "motion_weight",
            PackageValue::Integer(i64::try_from(spec.global_motion_weight).unwrap_or(i64::MAX)),
        ),
        (
            "maximum_candidates",
            PackageValue::Integer(i64::try_from(plan.maximum_candidates()).unwrap_or(i64::MAX)),
        ),
    ])
}

/// Decode and validate a complete typed plan.
pub fn decode_counterpoint_plan(
    value: &PackageValue,
) -> Result<CounterpointPlan, CounterpointPackageError> {
    let fields = fields(value)?;
    let frames = list(get(fields, "frames")?)?
        .iter()
        .map(decode_frame)
        .collect::<Result<Vec<_>, _>>()?;
    let ranges = decode_ranges(get(fields, "ranges")?)?;
    let mut spec = match text(get(fields, "rules")?)? {
        "chorale" => CounterpointSpec::chorale(ranges),
        "fux" => CounterpointSpec::fux(ranges),
        value => return wire(format!("unknown counterpoint rule family `{value}`")),
    };
    spec = spec
        .with_inference_palette(
            list(get(fields, "palette")?)?
                .iter()
                .map(|value| u8_value(value, "palette pitch class"))
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map_err(plan)?;
    spec.global_motion_weight = u64_value(get(fields, "motion_weight")?, "motion weight")?;
    for anchor in list(get(fields, "anchors")?)? {
        spec = spec.with_anchor(decode_anchor(anchor)?);
    }
    CounterpointPlan::new(frames, spec)
        .map_err(plan)?
        .with_maximum_candidates(usize_value(
            get(fields, "maximum_candidates")?,
            "candidate bound",
        )?)
        .map_err(plan)
}

struct FrameComponent;
struct InferableFrameComponent;
struct RangesComponent;
struct AnchorComponent;
struct PlanComponent;
struct TransposeComponent;
struct PassthroughComponent(&'static str);
struct EmitComponent(&'static str);

impl ComponentImplementation for FrameComponent {
    fn key(&self) -> StableKey {
        stable(FRAME)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let pitches = list(&request.input)
            .map_err(component_error)?
            .iter()
            .map(|value| u8_component(value, "pitch class"))
            .collect::<Result<Vec<_>, _>>()?;
        CounterpointHarmony::prescribed(pitches)
            .map(|frame| encode_frame(&frame))
            .map_err(component_error)
    }
}
impl ComponentImplementation for InferableFrameComponent {
    fn key(&self) -> StableKey {
        stable(INFERABLE_FRAME)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        if !matches!(request.input, PackageValue::Unit) {
            return Err(component_error(
                "inferable_frame accepts no positional input",
            ));
        }
        Ok(encode_frame(&CounterpointHarmony::inferable()))
    }
}
impl ComponentImplementation for RangesComponent {
    fn key(&self) -> StableKey {
        stable(RANGES)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let defaults = SatbRanges::choral();
        let pair = |voice: &str, default: VoiceRange| -> Result<VoiceRange, ComponentError> {
            request
                .parameters
                .get(&stable(voice))
                .map_or(Ok(default), |value| {
                    let values = list(value).map_err(component_error)?;
                    if values.len() != 2 {
                        return Err(component_error(format!("{voice} range needs [low, high]")));
                    }
                    VoiceRange::new(
                        u8_component(&values[0], "range low")?,
                        u8_component(&values[1], "range high")?,
                    )
                    .map_err(component_error)
                })
        };
        Ok(encode_ranges(SatbRanges {
            bass: pair("bass", defaults.bass)?,
            tenor: pair("tenor", defaults.tenor)?,
            alto: pair("alto", defaults.alto)?,
            soprano: pair("soprano", defaults.soprano)?,
        }))
    }
}
impl ComponentImplementation for AnchorComponent {
    fn key(&self) -> StableKey {
        stable(ANCHOR)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let values = list(&request.input).map_err(component_error)?;
        if values.len() != 3 {
            return Err(component_error(
                "anchor expects voice, position, and MIDI pitch",
            ));
        }
        let voice = decode_voice(text_component(&values[0])?).map_err(component_error)?;
        let position = usize_component(&values[1], "anchor position")?;
        let pitch = u8_component(&values[2], "anchor pitch")?;
        Ok(encode_anchor(ManualVoiceAnchor::new(
            position, voice, pitch,
        )))
    }
}
impl ComponentImplementation for PlanComponent {
    fn key(&self) -> StableKey {
        stable(PLAN)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        plan_from_request(request)
            .map(|value| encode_counterpoint_plan(&value))
            .map_err(component_error)
    }
}
impl ComponentImplementation for TransposeComponent {
    fn key(&self) -> StableKey {
        stable(TRANSPOSE)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let plan = decode_counterpoint_plan(&request.input).map_err(component_error)?;
        let semitones = request
            .parameters
            .get(&stable("semitones"))
            .ok_or_else(|| component_error("transpose requires semitones"))
            .and_then(|value| integer_component(value, "semitones"))?;
        transpose_plan(&plan, semitones)
            .map(|value| encode_counterpoint_plan(&value))
            .map_err(component_error)
    }
}
impl ComponentImplementation for PassthroughComponent {
    fn key(&self) -> StableKey {
        stable(self.0)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        Ok(request.input.clone())
    }
}
impl ComponentImplementation for EmitComponent {
    fn key(&self) -> StableKey {
        stable(self.0)
    }
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let plan = decode_counterpoint_plan(&request.input).map_err(component_error)?;
        Ok(PackageValue::Text(format!(
            "satb_plan(frames={}, anchors={}, rules={:?})",
            plan.frames().len(),
            plan.spec().anchors.len(),
            plan.spec().tradition
        )))
    }
}

fn plan_from_request(
    request: &ComponentRequest,
) -> Result<CounterpointPlan, CounterpointPackageError> {
    let frames = list(&request.input)?
        .iter()
        .map(decode_frame)
        .collect::<Result<Vec<_>, _>>()?;
    let ranges = request
        .parameters
        .get(&stable("ranges"))
        .map_or(Ok(SatbRanges::choral()), decode_ranges)?;
    let rules = request
        .parameters
        .get(&stable("rules"))
        .map_or(Ok("chorale"), text)?;
    let mut spec = match rules {
        "chorale" => CounterpointSpec::chorale(ranges),
        "fux" => CounterpointSpec::fux(ranges),
        value => return wire(format!("unknown rule family `{value}`")),
    };
    if let Some(palette) = request.parameters.get(&stable("palette")) {
        spec = spec
            .with_inference_palette(
                list(palette)?
                    .iter()
                    .map(|value| u8_value(value, "palette"))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(plan)?;
    }
    if let Some(weight) = request.parameters.get(&stable("motion_weight")) {
        spec.global_motion_weight = u64_value(weight, "motion weight")?;
    }
    if let Some(anchors) = request.parameters.get(&stable("anchors")) {
        for anchor in list(anchors)? {
            spec = spec.with_anchor(decode_anchor(anchor)?);
        }
    }
    let plan_value = CounterpointPlan::new(frames, spec).map_err(plan)?;
    let maximum = request
        .parameters
        .get(&stable("maximum_candidates"))
        .map_or(Ok(4096), |value| usize_value(value, "candidate bound"))?;
    plan_value.with_maximum_candidates(maximum).map_err(plan)
}

fn transpose_plan(
    source: &CounterpointPlan,
    semitones: i64,
) -> Result<CounterpointPlan, CounterpointPackageError> {
    let shift_pc = |pitch: u8| (i64::from(pitch) + semitones).rem_euclid(12) as u8;
    let shift_note = |pitch: u8| -> Result<u8, CounterpointPackageError> {
        u8::try_from(i64::from(pitch) + semitones).map_err(|_| {
            CounterpointPackageError::Plan(
                "transposition moves a MIDI pitch outside 0..=127".to_owned(),
            )
        })
    };
    let frames = source
        .frames()
        .iter()
        .map(|frame| match frame {
            CounterpointHarmony::Prescribed(pitches) => {
                CounterpointHarmony::prescribed(pitches.iter().map(|pitch| shift_pc(*pitch)))
                    .map_err(plan)
            }
            CounterpointHarmony::Inferable => Ok(CounterpointHarmony::Inferable),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ranges = source.spec().ranges;
    let mut spec = match source.spec().tradition {
        CounterpointTradition::ChoraleVoiceLeading => CounterpointSpec::chorale(SatbRanges {
            bass: VoiceRange::new(shift_note(ranges.bass.low)?, shift_note(ranges.bass.high)?)
                .map_err(plan)?,
            tenor: VoiceRange::new(
                shift_note(ranges.tenor.low)?,
                shift_note(ranges.tenor.high)?,
            )
            .map_err(plan)?,
            alto: VoiceRange::new(shift_note(ranges.alto.low)?, shift_note(ranges.alto.high)?)
                .map_err(plan)?,
            soprano: VoiceRange::new(
                shift_note(ranges.soprano.low)?,
                shift_note(ranges.soprano.high)?,
            )
            .map_err(plan)?,
        }),
        CounterpointTradition::FuxSpecies => CounterpointSpec::fux(SatbRanges {
            bass: VoiceRange::new(shift_note(ranges.bass.low)?, shift_note(ranges.bass.high)?)
                .map_err(plan)?,
            tenor: VoiceRange::new(
                shift_note(ranges.tenor.low)?,
                shift_note(ranges.tenor.high)?,
            )
            .map_err(plan)?,
            alto: VoiceRange::new(shift_note(ranges.alto.low)?, shift_note(ranges.alto.high)?)
                .map_err(plan)?,
            soprano: VoiceRange::new(
                shift_note(ranges.soprano.low)?,
                shift_note(ranges.soprano.high)?,
            )
            .map_err(plan)?,
        }),
    };
    spec = spec
        .with_inference_palette(
            source
                .spec()
                .inference_palette
                .iter()
                .map(|pitch| shift_pc(*pitch)),
        )
        .map_err(plan)?;
    spec.global_motion_weight = source.spec().global_motion_weight;
    for anchor in &source.spec().anchors {
        spec = spec.with_anchor(ManualVoiceAnchor::new(
            anchor.position,
            anchor.voice,
            shift_note(anchor.pitch)?,
        ));
    }
    CounterpointPlan::new(frames, spec)
        .map_err(plan)?
        .with_maximum_candidates(source.maximum_candidates())
        .map_err(plan)
}

fn encode_frame(value: &CounterpointHarmony) -> PackageValue {
    match value {
        CounterpointHarmony::Prescribed(pitches) => variant(
            "neume.counterpoint.frame.prescribed",
            PackageValue::List(
                pitches
                    .iter()
                    .map(|pitch| PackageValue::Integer(i64::from(*pitch)))
                    .collect(),
            ),
        ),
        CounterpointHarmony::Inferable => {
            variant("neume.counterpoint.frame.inferable", PackageValue::Unit)
        }
    }
}
fn decode_frame(value: &PackageValue) -> Result<CounterpointHarmony, CounterpointPackageError> {
    let PackageValue::Variant { tag, value } = value else {
        return wire("expected tagged counterpoint frame");
    };
    match tag.as_str() {
        "neume.counterpoint.frame.prescribed" => CounterpointHarmony::prescribed(
            list(value)?
                .iter()
                .map(|pitch| u8_value(pitch, "pitch class"))
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map_err(plan),
        "neume.counterpoint.frame.inferable" if matches!(value.as_ref(), PackageValue::Unit) => {
            Ok(CounterpointHarmony::Inferable)
        }
        other => wire(format!("unknown frame tag `{other}`")),
    }
}
fn encode_ranges(value: SatbRanges) -> PackageValue {
    record(SatbVoice::ALL.map(|voice| {
        let range = value.get(voice);
        (
            voice.as_str(),
            PackageValue::List(vec![
                PackageValue::Integer(i64::from(range.low)),
                PackageValue::Integer(i64::from(range.high)),
            ]),
        )
    }))
}
fn decode_ranges(value: &PackageValue) -> Result<SatbRanges, CounterpointPackageError> {
    let fields = fields(value)?;
    let range = |voice: &str| -> Result<VoiceRange, CounterpointPackageError> {
        let pair = list(get(fields, voice)?)?;
        if pair.len() != 2 {
            return wire(format!("{voice} range needs two pitches"));
        }
        VoiceRange::new(
            u8_value(&pair[0], "range low")?,
            u8_value(&pair[1], "range high")?,
        )
        .map_err(plan)
    };
    Ok(SatbRanges {
        bass: range("bass")?,
        tenor: range("tenor")?,
        alto: range("alto")?,
        soprano: range("soprano")?,
    })
}
fn encode_anchor(value: ManualVoiceAnchor) -> PackageValue {
    record([
        (
            "position",
            PackageValue::Integer(i64::try_from(value.position).unwrap_or(i64::MAX)),
        ),
        ("voice", PackageValue::Text(value.voice.as_str().to_owned())),
        ("pitch", PackageValue::Integer(i64::from(value.pitch))),
    ])
}
fn decode_anchor(value: &PackageValue) -> Result<ManualVoiceAnchor, CounterpointPackageError> {
    let fields = fields(value)?;
    Ok(ManualVoiceAnchor::new(
        usize_value(get(fields, "position")?, "anchor position")?,
        decode_voice(text(get(fields, "voice")?)?)?,
        u8_value(get(fields, "pitch")?, "anchor pitch")?,
    ))
}
fn decode_voice(value: &str) -> Result<SatbVoice, CounterpointPackageError> {
    match value {
        "bass" => Ok(SatbVoice::Bass),
        "tenor" => Ok(SatbVoice::Tenor),
        "alto" => Ok(SatbVoice::Alto),
        "soprano" => Ok(SatbVoice::Soprano),
        other => wire(format!("unknown SATB voice `{other}`")),
    }
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, CounterpointPackageError> {
    let mut value = ComponentContract::new(
        key(name)?,
        kind,
        summary,
        "Finite SATB or species-counterpoint structural material.",
        "Correct the frame, range, anchor, rule-family, or finite-bound argument.",
    );
    if let Some(input) = input {
        value = value.with_input_sort(key(input)?);
    }
    Ok(value.with_output_sort(key(output)?))
}
fn optional(
    name: &str,
    kind: ParameterValueKind,
    summary: &str,
) -> Result<ComponentParameter, CounterpointPackageError> {
    Ok(ComponentParameter::optional(key(name)?, kind, summary))
}
fn record<const N: usize>(values: [(&str, PackageValue); N]) -> PackageValue {
    PackageValue::Record(
        values
            .into_iter()
            .map(|(name, value)| (stable(name), value))
            .collect(),
    )
}
fn variant(tag: &str, value: PackageValue) -> PackageValue {
    PackageValue::Variant {
        tag: stable(tag),
        value: Box::new(value),
    }
}
fn fields(
    value: &PackageValue,
) -> Result<&BTreeMap<StableKey, PackageValue>, CounterpointPackageError> {
    match value {
        PackageValue::Record(fields) => Ok(fields),
        _ => wire("expected record"),
    }
}
fn list(value: &PackageValue) -> Result<&[PackageValue], CounterpointPackageError> {
    match value {
        PackageValue::List(values) => Ok(values),
        _ => wire("expected list"),
    }
}
fn get<'a>(
    fields: &'a BTreeMap<StableKey, PackageValue>,
    name: &str,
) -> Result<&'a PackageValue, CounterpointPackageError> {
    fields
        .get(&stable(name))
        .ok_or_else(|| CounterpointPackageError::Wire(format!("missing `{name}`")))
}
fn text(value: &PackageValue) -> Result<&str, CounterpointPackageError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => wire("expected text"),
    }
}
fn u8_value(value: &PackageValue, label: &str) -> Result<u8, CounterpointPackageError> {
    match value {
        PackageValue::Integer(value) => u8::try_from(*value)
            .map_err(|_| CounterpointPackageError::Wire(format!("{label} is outside 0..=255"))),
        _ => wire(format!("{label} must be an integer")),
    }
}
fn u64_value(value: &PackageValue, label: &str) -> Result<u64, CounterpointPackageError> {
    match value {
        PackageValue::Integer(value) => u64::try_from(*value)
            .map_err(|_| CounterpointPackageError::Wire(format!("{label} must be nonnegative"))),
        _ => wire(format!("{label} must be an integer")),
    }
}
fn usize_value(value: &PackageValue, label: &str) -> Result<usize, CounterpointPackageError> {
    usize::try_from(u64_value(value, label)?)
        .map_err(|_| CounterpointPackageError::Wire(format!("{label} is too large")))
}
fn integer_component(value: &PackageValue, label: &str) -> Result<i64, ComponentError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => Err(component_error(format!("{label} must be an integer"))),
    }
}
fn u8_component(value: &PackageValue, label: &str) -> Result<u8, ComponentError> {
    integer_component(value, label).and_then(|value| {
        u8::try_from(value).map_err(|_| component_error(format!("{label} is outside MIDI range")))
    })
}
fn usize_component(value: &PackageValue, label: &str) -> Result<usize, ComponentError> {
    integer_component(value, label).and_then(|value| {
        usize::try_from(value).map_err(|_| component_error(format!("{label} must be nonnegative")))
    })
}
fn text_component(value: &PackageValue) -> Result<&str, ComponentError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(component_error("expected symbol or text")),
    }
}
fn stable(value: &str) -> StableKey {
    StableKey::new(value).expect("built-in counterpoint key is valid")
}
fn key(value: &str) -> Result<StableKey, CounterpointPackageError> {
    StableKey::new(value).map_err(identity)
}
fn identity(error: impl std::fmt::Display) -> CounterpointPackageError {
    CounterpointPackageError::Identity(error.to_string())
}
fn plan(error: impl std::fmt::Display) -> CounterpointPackageError {
    CounterpointPackageError::Plan(error.to_string())
}
fn wire<T>(detail: impl Into<String>) -> Result<T, CounterpointPackageError> {
    Err(CounterpointPackageError::Wire(detail.into()))
}
fn component_error(error: impl std::fmt::Display) -> ComponentError {
    ComponentError::new(stable("neume.counterpoint.invalid"), error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_package::{PackageRegistry, RegistryId};

    #[test]
    fn package_registers_and_plan_round_trips() {
        let mut registry = PackageRegistry::new(RegistryId::new("test.counterpoint").unwrap());
        let snapshot = registry
            .register(counterpoint_package_definition().unwrap())
            .unwrap();
        assert_eq!(snapshot.packages().len(), 1);
        snapshot
            .review_records()
            .expect("bundled counterpoint review is complete");
        let plan =
            CounterpointPlan::new(
                vec![CounterpointHarmony::prescribed([0, 4, 7]).unwrap()],
                CounterpointSpec::chorale(SatbRanges::choral())
                    .with_anchor(ManualVoiceAnchor::new(0, SatbVoice::Bass, 48)),
            )
            .unwrap()
            .with_maximum_candidates(32)
            .unwrap();
        let decoded = decode_counterpoint_plan(&encode_counterpoint_plan(&plan)).unwrap();
        assert_eq!(decoded.frames(), plan.frames());
        assert_eq!(decoded.spec(), plan.spec());
        assert_eq!(decoded.maximum_candidates(), 32);
    }
}
