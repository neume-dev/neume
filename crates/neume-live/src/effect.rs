//! Per-track effect chain: serialisable parameter slot + runtime
//! processor that instantiates the matching `neume_dsp` effect.

use neume_dsp::automate::Automatable;
use neume_dsp::{
    CompressorParams, DelayParams, EqEightParams, LimiterParams, ReverbParams, SaturatorParams,
};
use neume_rt::PluginHost;
use serde::{Deserialize, Serialize};

/// Sample rate used to instantiate a DSP effect purely to read back
/// its parameter struct in [`effect_kind_from_dsl`]. The stored
/// parameters are sample-rate independent (times in seconds, gains in
/// dB, frequencies in Hz), so any positive rate reads back the same
/// values; the live chain reinstantiates each effect at the real
/// device rate through [`EffectChain::from_slots`].
const CONVERT_SAMPLE_RATE: f32 = 48_000.0;

/// Failure modes for [`effect_kind_from_dsl`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum EffectBuildError {
    /// The effect kind tag is not one of the six insert-effect kinds.
    /// Send-return-only kinds (`bit_crush`, `coarse_pitch`, `formant`)
    /// and unknown tags both land here.
    #[error(
        "`{0}` is not an insert effect kind (use one of: eq, compressor, reverb, delay, saturator, limiter)"
    )]
    UnknownKind(String),
    /// A keyword argument did not resolve to any parameter on the
    /// named effect.
    #[error("insert effect `{kind}` has no parameter `{param}`")]
    UnknownParam {
        /// Effect kind tag.
        kind: String,
        /// Unrecognised parameter name.
        param: String,
    },
}

/// Apply each `(name, value)` kwarg to `effect` via its automatable
/// surface, rejecting the first name that does not resolve.
fn apply_kwargs(
    kind: &str,
    effect: &mut dyn Automatable,
    kwargs: &[(&str, f32)],
) -> Result<(), EffectBuildError> {
    for (key, value) in kwargs {
        if !effect.set_field(key, *value) {
            return Err(EffectBuildError::UnknownParam {
                kind: kind.to_owned(),
                param: (*key).to_owned(),
            });
        }
    }
    Ok(())
}

/// Convert a DSL `fx <track> : <kind> kw=v ...` effect declaration into
/// a typed [`EffectKind`]. Kwarg names are resolved through the same
/// [`Automatable`] alias table the send-return path uses, so `decay`,
/// `Decay`, and `decay_s` all address the reverb decay field.
///
/// Only the six insert-effect kinds are accepted; send-return-only
/// kinds and unknown tags produce [`EffectBuildError::UnknownKind`],
/// and an unresolved kwarg produces [`EffectBuildError::UnknownParam`].
///
/// # Errors
///
/// See [`EffectBuildError`].
pub fn effect_kind_from_dsl(
    kind: &str,
    kwargs: &[(&str, f32)],
) -> Result<EffectKind, EffectBuildError> {
    let tag = kind.trim().to_ascii_lowercase();
    match tag.as_str() {
        "reverb" => {
            let mut e = neume_dsp::Reverb::new(CONVERT_SAMPLE_RATE);
            e.set_params(ReverbParams {
                predelay_ms: 12.0,
                size: 0.65,
                decay_s: 1.8,
                damping: 0.45,
                width: 1.0,
                mix: 1.0,
            });
            apply_kwargs("reverb", &mut e, kwargs)?;
            Ok(EffectKind::Reverb(*e.params()))
        }
        "delay" => {
            let mut e = neume_dsp::Delay::new(CONVERT_SAMPLE_RATE);
            e.set_params(DelayParams {
                time_l_s: 0.375,
                time_r_s: 0.500,
                feedback: 0.4,
                cross_feed: 0.15,
                lp_hz: 8_000.0,
                hp_hz: 80.0,
                mix: 0.5,
            });
            apply_kwargs("delay", &mut e, kwargs)?;
            Ok(EffectKind::Delay(*e.params()))
        }
        "compressor" => {
            let mut e = neume_dsp::Compressor::new(CONVERT_SAMPLE_RATE);
            e.set_params(CompressorParams::default());
            apply_kwargs("compressor", &mut e, kwargs)?;
            Ok(EffectKind::Compressor(*e.params()))
        }
        "limiter" => {
            let mut e = neume_dsp::Limiter::new(CONVERT_SAMPLE_RATE);
            e.set_params(LimiterParams {
                ceiling_db: -1.0,
                lookahead_ms: 2.0,
                release_ms: 80.0,
            });
            apply_kwargs("limiter", &mut e, kwargs)?;
            Ok(EffectKind::Limiter(*e.params()))
        }
        "saturator" => {
            let mut e = neume_dsp::Saturator::new();
            e.set_params(SaturatorParams::default());
            apply_kwargs("saturator", &mut e, kwargs)?;
            Ok(EffectKind::Saturator(*e.params()))
        }
        "eq" | "eq_eight" | "eqeight" => {
            let mut e =
                neume_dsp::EqEight::from_params(CONVERT_SAMPLE_RATE, &EqEightParams::default());
            apply_kwargs("eq", &mut e, kwargs)?;
            Ok(EffectKind::Eq(e.params_snapshot()))
        }
        other => Err(EffectBuildError::UnknownKind(other.to_owned())),
    }
}

/// One stored effect's parameters, tagged by kind. Serialisable as
/// part of a `Session`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectKind {
    /// EQ Eight.
    Eq(EqEightParams),
    /// Feedforward compressor.
    Compressor(CompressorParams),
    /// FDN reverb.
    Reverb(ReverbParams),
    /// Stereo delay with cross-feed.
    Delay(DelayParams),
    /// Waveshaping saturator.
    Saturator(SaturatorParams),
    /// Lookahead peak limiter.
    Limiter(LimiterParams),
}

/// One slot in the per-track effect chain. The `enabled` flag is
/// independent from the effect's own bypass / mix controls so a user
/// can take an entire slot offline without losing its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectSlot {
    /// Display name (defaults to the effect kind's name).
    pub name: String,
    /// `true` if the slot should process audio; `false` skips it.
    pub enabled: bool,
    /// Tagged parameter set.
    pub kind: EffectKind,
}

impl EffectSlot {
    /// New slot wrapping `kind` with `enabled = true` and a name
    /// derived from the kind tag.
    #[must_use]
    pub fn new(kind: EffectKind) -> Self {
        let name = match &kind {
            EffectKind::Eq(_) => "EQ",
            EffectKind::Compressor(_) => "Compressor",
            EffectKind::Reverb(_) => "Reverb",
            EffectKind::Delay(_) => "Delay",
            EffectKind::Saturator(_) => "Saturator",
            EffectKind::Limiter(_) => "Limiter",
        };
        Self {
            name: name.to_owned(),
            enabled: true,
            kind,
        }
    }
}

/// Runtime processor for one effect chain. Wraps the audio-thread
/// instances; not serialisable.
pub struct EffectChain {
    sample_rate: f32,
    // Slots stay present in normal operation. `Option` supplies a
    // no-allocation move seam for a prepared session replacement: an
    // unchanged node can move to the candidate chain while the fresh
    // candidate node moves into preallocated retirement storage.
    nodes: Vec<Option<EffectNode>>,
}

struct EffectNode {
    enabled: bool,
    instance: EffectInstance,
    /// Display name; populated from [`EffectSlot::name`] for DSP
    /// effects and from the caller for plugin host slots. Read back
    /// through [`EffectChain::names`].
    name: String,
}

enum EffectInstance {
    Eq(Box<neume_dsp::EqEight>),
    Compressor(Box<neume_dsp::Compressor>),
    Reverb(Box<neume_dsp::Reverb>),
    Delay(Box<neume_dsp::Delay>),
    Saturator(Box<neume_dsp::Saturator>),
    Limiter(Box<neume_dsp::Limiter>),
    /// CLAP plugin host slot. The boxed [`PluginHost`] must already
    /// be activated at the same sample rate as the enclosing chain.
    Clap(Box<dyn PluginHost>),
    /// VST3 plugin host slot. Same activation contract as `Clap`.
    Vst3(Box<dyn PluginHost>),
}

/// Counts produced by one prepared effect-chain state transfer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EffectChainTransferReport {
    /// Runtime nodes whose identity, occurrence, and complete slot
    /// description matched and whose DSP state moved to the candidate.
    pub(crate) preserved: usize,
    /// Candidate nodes that retained their fresh state because their
    /// source occurrence was new or changed.
    pub(crate) reset: usize,
    /// Source nodes with no compatible candidate occurrence. Their
    /// destruction is deferred in the plan's retirement storage.
    pub(crate) dropped: usize,
}

/// A concrete, one-use node transfer prepared from serialised effect
/// slots. All identity matching and allocation happen in
/// [`EffectChainTransferPlan::prepare`].
pub(crate) struct EffectChainTransferPlan {
    /// Candidate slot index to compatible source slot index.
    source_for_candidate: Vec<Option<usize>>,
    source_authored_len: usize,
    candidate_authored_len: usize,
    /// Holds every node displaced from the two chains. Its capacity is
    /// fixed during preparation, so applying the plan only moves values.
    retired: Vec<EffectNode>,
    report: EffectChainTransferReport,
}

impl EffectChainTransferPlan {
    /// Match effect slots by `(name, kind, occurrence)`, then require
    /// the complete slot value to agree before preserving runtime
    /// state. A parameter or enabled-state edit therefore resets that
    /// occurrence to the candidate's freshly built node.
    pub(crate) fn prepare(source: &[EffectSlot], candidate: &[EffectSlot]) -> Self {
        let mut source_for_candidate = Vec::with_capacity(candidate.len());
        let mut preserved = 0usize;

        for (candidate_index, candidate_slot) in candidate.iter().enumerate() {
            let occurrence = candidate[..candidate_index]
                .iter()
                .filter(|slot| same_effect_identity(slot, candidate_slot))
                .count();
            let source_match = source
                .iter()
                .enumerate()
                .filter(|(_, slot)| same_effect_identity(slot, candidate_slot))
                .nth(occurrence)
                .and_then(|(index, slot)| (slot == candidate_slot).then_some(index));
            preserved += usize::from(source_match.is_some());
            source_for_candidate.push(source_match);
        }

        Self {
            source_for_candidate,
            source_authored_len: source.len(),
            candidate_authored_len: candidate.len(),
            // Each preserved source node displaces one fresh candidate
            // node and every other source node is dropped. The sum is
            // exactly `source.len()`.
            retired: Vec::with_capacity(source.len()),
            report: EffectChainTransferReport {
                preserved,
                reset: candidate.len().saturating_sub(preserved),
                dropped: source.len().saturating_sub(preserved),
            },
        }
    }

    #[must_use]
    pub(crate) fn report(&self) -> EffectChainTransferReport {
        self.report
    }

    /// Move compatible nodes into `candidate` without allocating,
    /// growing a vector, constructing an effect, or destroying a node.
    /// Displaced and unmatched nodes remain owned by this plan for
    /// teardown after the callback returns. Runtime-only CLAP and VST3
    /// suffix nodes added with `push_clap` or `push_vst3` are outside
    /// the authored [`EffectSlot`] witness and remain in their original
    /// chain. Their owning plugin runtime transfers them separately.
    pub(crate) fn apply(
        &mut self,
        source: &mut EffectChain,
        candidate: &mut EffectChain,
    ) -> EffectChainTransferReport {
        assert!(
            self.retired.is_empty(),
            "an effect transfer plan can only be applied once"
        );
        assert!(source.nodes.len() >= self.source_authored_len);
        assert!(candidate.nodes.len() >= self.candidate_authored_len);

        for (candidate_index, source_index) in self.source_for_candidate.iter().copied().enumerate()
        {
            let Some(source_index) = source_index else {
                continue;
            };
            let fresh = candidate.nodes[candidate_index]
                .take()
                .expect("prepared candidate effect slot is populated");
            let preserved = source.nodes[source_index]
                .take()
                .expect("compatible source effect slot is populated");
            self.retired.push(fresh);
            candidate.nodes[candidate_index] = Some(preserved);
        }
        for node in &mut source.nodes[..self.source_authored_len] {
            if let Some(node) = node.take() {
                self.retired.push(node);
            }
        }

        debug_assert_eq!(self.retired.len(), self.retired.capacity());
        self.report
    }

    #[cfg(test)]
    fn retired_len(&self) -> usize {
        self.retired.len()
    }
}

fn same_effect_identity(left: &EffectSlot, right: &EffectSlot) -> bool {
    left.name == right.name
        && std::mem::discriminant(&left.kind) == std::mem::discriminant(&right.kind)
}

impl EffectChain {
    /// Construct an empty chain at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            nodes: Vec::new(),
        }
    }

    /// Build a chain from a slice of serialised slots.
    #[must_use]
    pub fn from_slots(sample_rate: f32, slots: &[EffectSlot]) -> Self {
        let mut chain = Self::new(sample_rate);
        for slot in slots {
            chain.push(slot);
        }
        chain
    }

    /// Append a slot to the chain.
    pub fn push(&mut self, slot: &EffectSlot) {
        let instance = match &slot.kind {
            EffectKind::Eq(p) => EffectInstance::Eq(Box::new(neume_dsp::EqEight::from_params(
                self.sample_rate,
                p,
            ))),
            EffectKind::Compressor(p) => {
                let mut c = neume_dsp::Compressor::new(self.sample_rate);
                c.set_params(*p);
                EffectInstance::Compressor(Box::new(c))
            }
            EffectKind::Reverb(p) => {
                let mut r = neume_dsp::Reverb::new(self.sample_rate);
                r.set_params(*p);
                EffectInstance::Reverb(Box::new(r))
            }
            EffectKind::Delay(p) => {
                let mut d = neume_dsp::Delay::new(self.sample_rate);
                d.set_params(*p);
                EffectInstance::Delay(Box::new(d))
            }
            EffectKind::Saturator(p) => {
                let mut s = neume_dsp::Saturator::new();
                s.set_params(*p);
                EffectInstance::Saturator(Box::new(s))
            }
            EffectKind::Limiter(p) => {
                let mut l = neume_dsp::Limiter::new(self.sample_rate);
                l.set_params(*p);
                EffectInstance::Limiter(Box::new(l))
            }
        };
        self.nodes.push(Some(EffectNode {
            enabled: slot.enabled,
            instance,
            name: slot.name.clone(),
        }));
    }

    /// Append an already-activated CLAP plugin host as an effect
    /// slot. The host's `activate` must have been called at the
    /// chain's sample rate before this; the chain feeds 1-frame
    /// stereo blocks through `process` on each
    /// [`EffectChain::process_frame`] call.
    ///
    /// Per-frame block calls keep dispatch simple but can be slow for
    /// plugins that prefer larger blocks.
    pub fn push_clap(&mut self, name: impl Into<String>, host: Box<dyn PluginHost>) {
        self.nodes.push(Some(EffectNode {
            enabled: true,
            instance: EffectInstance::Clap(host),
            name: name.into(),
        }));
    }

    /// Append an already-activated VST3 plugin host as an effect
    /// slot. Same activation contract and frame-dispatch caveat as
    /// [`EffectChain::push_clap`].
    pub fn push_vst3(&mut self, name: impl Into<String>, host: Box<dyn PluginHost>) {
        self.nodes.push(Some(EffectNode {
            enabled: true,
            instance: EffectInstance::Vst3(host),
            name: name.into(),
        }));
    }

    /// Display names of the effect slots in chain order. DSP slots
    /// carry their [`EffectSlot::name`]; plugin-host slots carry the
    /// name supplied at [`EffectChain::push_clap`] /
    /// [`EffectChain::push_vst3`].
    #[must_use]
    pub fn names(&self) -> Vec<&str> {
        self.nodes
            .iter()
            .filter_map(|node| node.as_ref().map(|node| node.name.as_str()))
            .collect()
    }

    /// Number of effects in the chain.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// `true` if the chain has no slots.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Process one stereo frame through the chain in place.
    #[inline]
    pub fn process_frame(&mut self, left: &mut f32, right: &mut f32) {
        for node in self.nodes.iter_mut().filter_map(Option::as_mut) {
            if !node.enabled {
                continue;
            }
            match &mut node.instance {
                EffectInstance::Eq(e) => e.process_frame(left, right),
                EffectInstance::Compressor(c) => c.process_frame(left, right),
                EffectInstance::Reverb(r) => r.process_frame(left, right),
                EffectInstance::Delay(d) => d.process_frame(left, right),
                EffectInstance::Saturator(s) => s.process_frame(left, right),
                EffectInstance::Limiter(l) => l.process_frame(left, right),
                EffectInstance::Clap(h) | EffectInstance::Vst3(h) => {
                    // Plugin hosts expose a block API; in frame mode
                    // we feed a 1-frame stereo block. Errors silently
                    // pass through so a dead plugin slot does not
                    // break the chain.
                    let input = [*left, *right];
                    let mut output = [0.0f32; 2];
                    if h.process(&input, &mut output, &[]).is_ok() {
                        *left = output[0];
                        *right = output[1];
                    }
                }
            }
        }
    }

    /// Process an interleaved stereo buffer through the chain.
    pub fn process_buffer(&mut self, interleaved: &mut [f32]) {
        debug_assert_eq!(interleaved.len() % 2, 0);
        let mut i = 0;
        while i + 1 < interleaved.len() {
            let (mut l, mut r) = (interleaved[i], interleaved[i + 1]);
            self.process_frame(&mut l, &mut r);
            interleaved[i] = l;
            interleaved[i + 1] = r;
            i += 2;
        }
    }

    #[cfg(test)]
    fn instance_addresses(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .filter_map(Option::as_ref)
            .map(|node| match &node.instance {
                EffectInstance::Eq(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Compressor(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Reverb(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Delay(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Saturator(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Limiter(value) => std::ptr::from_ref(value.as_ref()).addr(),
                EffectInstance::Clap(value) | EffectInstance::Vst3(value) => {
                    std::ptr::from_ref(value.as_ref()).cast::<()>().addr()
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_name_matches_kind() {
        let slot = EffectSlot::new(EffectKind::Reverb(ReverbParams::default()));
        assert_eq!(slot.name, "Reverb");
        assert!(slot.enabled);
    }

    #[test]
    fn empty_chain_is_transparent() {
        let mut chain = EffectChain::new(48_000.0);
        assert!(chain.is_empty());
        let mut l = 0.5_f32;
        let mut r = -0.3_f32;
        chain.process_frame(&mut l, &mut r);
        assert!((l - 0.5).abs() < 1e-6);
        assert!((r + 0.3).abs() < 1e-6);
    }

    #[test]
    fn from_slots_round_trips() {
        let slots = vec![
            EffectSlot::new(EffectKind::Eq(EqEightParams::default())),
            EffectSlot::new(EffectKind::Compressor(CompressorParams::default())),
            EffectSlot::new(EffectKind::Saturator(SaturatorParams::default())),
        ];
        let chain = EffectChain::from_slots(48_000.0, &slots);
        assert_eq!(chain.len(), 3);
    }

    #[test]
    fn disabled_slot_is_skipped() {
        let mut slot = EffectSlot::new(EffectKind::Saturator(SaturatorParams {
            curve: neume_dsp::Curve::Hard,
            drive_db: 30.0,
            output_db: 0.0,
            oversample: false,
            mix: 1.0,
        }));
        slot.enabled = false;
        let mut chain = EffectChain::from_slots(48_000.0, &[slot]);
        let mut l = 0.7_f32;
        let mut r = 0.7_f32;
        chain.process_frame(&mut l, &mut r);
        // Disabled saturator does not engage the hard clip.
        assert!((l - 0.7).abs() < 1e-6);
    }

    #[test]
    fn prepared_transfer_moves_unchanged_tail_and_resets_changed_occurrence() {
        let mut echo = EffectSlot::new(EffectKind::Delay(DelayParams {
            time_l_s: 0.002,
            time_r_s: 0.002,
            feedback: 0.8,
            cross_feed: 0.0,
            lp_hz: 18_000.0,
            hp_hz: 20.0,
            mix: 1.0,
        }));
        echo.name = "echo".into();
        let mut room = EffectSlot::new(EffectKind::Reverb(ReverbParams::default()));
        room.name = "room".into();
        let mut changed_room = room.clone();
        if let EffectKind::Reverb(params) = &mut changed_room.kind {
            params.decay_s += 1.0;
        }

        let source_slots = vec![echo.clone(), room];
        // Reordering is permitted. The exact echo occurrence moves;
        // the edited room occurrence remains the fresh candidate node.
        let candidate_slots = vec![changed_room, echo];
        let mut source = EffectChain::from_slots(1_000.0, &source_slots);
        let mut candidate = EffectChain::from_slots(1_000.0, &candidate_slots);
        let source_addresses = source.instance_addresses();
        let candidate_addresses = candidate.instance_addresses();

        let mut impulse = [1.0, 1.0];
        source.process_buffer(&mut impulse);

        let mut transfer = EffectChainTransferPlan::prepare(&source_slots, &candidate_slots);
        let retired_capacity = transfer.retired.capacity();
        let report = transfer.apply(&mut source, &mut candidate);

        assert_eq!(
            report,
            EffectChainTransferReport {
                preserved: 1,
                reset: 1,
                dropped: 1,
            }
        );
        assert_eq!(candidate.instance_addresses()[0], candidate_addresses[0]);
        assert_eq!(candidate.instance_addresses()[1], source_addresses[0]);
        assert_eq!(transfer.retired_len(), 2);
        assert_eq!(transfer.retired.capacity(), retired_capacity);

        let mut tail = [0.0; 32];
        candidate.process_buffer(&mut tail);
        assert!(
            tail.iter().any(|sample| sample.abs() > 1.0e-6),
            "the preserved delay state must still emit its tail"
        );

        let mut fresh = EffectChain::from_slots(1_000.0, &candidate_slots);
        let mut silence = [0.0; 32];
        fresh.process_buffer(&mut silence);
        assert!(silence.iter().all(|sample| sample.abs() <= 1.0e-9));
    }

    #[test]
    fn duplicate_effect_identity_is_matched_by_occurrence() {
        let mut first = EffectSlot::new(EffectKind::Saturator(SaturatorParams::default()));
        first.name = "color".into();
        let mut second = first.clone();
        if let EffectKind::Saturator(params) = &mut second.kind {
            params.drive_db = 9.0;
        }
        let source_slots = vec![first.clone(), second.clone()];
        let candidate_slots = vec![first, second];
        let mut source = EffectChain::from_slots(48_000.0, &source_slots);
        let source_addresses = source.instance_addresses();
        let mut candidate = EffectChain::from_slots(48_000.0, &candidate_slots);
        let mut transfer = EffectChainTransferPlan::prepare(&source_slots, &candidate_slots);
        let report = transfer.apply(&mut source, &mut candidate);
        assert_eq!(report.preserved, 2);
        assert_eq!(candidate.instance_addresses(), source_addresses);
    }

    #[test]
    fn runtime_plugin_suffix_stays_outside_authored_slot_transfer() {
        let slot = EffectSlot::new(EffectKind::Saturator(SaturatorParams::default()));
        let slots = vec![slot];
        let mut source = EffectChain::from_slots(48_000.0, &slots);
        let mut source_host = neume_rt::ClapHost::passthrough();
        source_host.activate(48_000.0, 64).unwrap();
        source.push_clap("source plugin", Box::new(source_host));
        let source_addresses = source.instance_addresses();

        let mut candidate = EffectChain::from_slots(48_000.0, &slots);
        let mut candidate_host = neume_rt::ClapHost::passthrough();
        candidate_host.activate(48_000.0, 64).unwrap();
        candidate.push_clap("candidate plugin", Box::new(candidate_host));
        let candidate_addresses = candidate.instance_addresses();

        let mut transfer = EffectChainTransferPlan::prepare(&slots, &slots);
        let retired_capacity = transfer.retired.capacity();
        let report = transfer.apply(&mut source, &mut candidate);

        assert_eq!(report.preserved, 1, "only the authored node is witnessed");
        assert_eq!(source.instance_addresses(), vec![source_addresses[1]]);
        assert_eq!(
            candidate.instance_addresses(),
            vec![source_addresses[0], candidate_addresses[1]]
        );
        assert_eq!(transfer.retired_len(), 1);
        assert_eq!(transfer.retired.capacity(), retired_capacity);
    }

    #[test]
    fn chain_with_clap_passthrough_does_not_panic() {
        let mut host = neume_rt::ClapHost::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let mut chain = EffectChain::new(48_000.0);
        chain.push_clap("Clap Pass", Box::new(host));
        assert_eq!(chain.names(), vec!["Clap Pass"]);
        let mut l = 0.25_f32;
        let mut r = -0.5_f32;
        chain.process_frame(&mut l, &mut r);
        assert!((l - 0.25).abs() < 1e-6);
        assert!((r + 0.5).abs() < 1e-6);
    }

    #[test]
    fn chain_with_vst3_passthrough_does_not_panic() {
        let mut host = neume_rt::Vst3Host::passthrough();
        host.activate(48_000.0, 64).unwrap();
        let mut chain = EffectChain::new(48_000.0);
        chain.push_vst3("Vst3 Pass", Box::new(host));
        let mut buf = vec![0.1f32, -0.2, 0.3, -0.4];
        chain.process_buffer(&mut buf);
        assert!((buf[0] - 0.1).abs() < 1e-6);
        assert!((buf[3] + 0.4).abs() < 1e-6);
    }

    #[test]
    fn slot_serializes_round_trip() {
        let slot = EffectSlot::new(EffectKind::Limiter(LimiterParams::default()));
        let json = serde_json::to_string(&slot).unwrap();
        let back: EffectSlot = serde_json::from_str(&json).unwrap();
        assert_eq!(slot, back);
    }

    #[test]
    fn effect_kind_from_dsl_applies_kwargs_and_aliases() {
        // `decay` aliases the reverb decay field; the converter must
        // resolve it and carry the value into the typed params.
        let kind = effect_kind_from_dsl("reverb", &[("decay", 3.5), ("mix", 0.8)]).unwrap();
        match kind {
            EffectKind::Reverb(p) => {
                assert!((p.decay_s - 3.5).abs() < 1e-6);
                assert!((p.mix - 0.8).abs() < 1e-6);
            }
            other => panic!("expected reverb, got {other:?}"),
        }
    }

    #[test]
    fn effect_kind_from_dsl_saturator_preserves_non_automatable_fields() {
        // `curve` and `oversample` are not automatable kwargs; the
        // converter must fall back to the saturator defaults for them
        // while honouring the drive kwarg.
        let kind = effect_kind_from_dsl("saturator", &[("drive", 18.0)]).unwrap();
        match kind {
            EffectKind::Saturator(p) => {
                assert!((p.drive_db - 18.0).abs() < 1e-6);
                assert_eq!(p.curve, SaturatorParams::default().curve);
                assert_eq!(p.oversample, SaturatorParams::default().oversample);
            }
            other => panic!("expected saturator, got {other:?}"),
        }
    }

    #[test]
    fn effect_kind_from_dsl_rejects_send_only_and_unknown_kinds() {
        // `bit_crush` is a valid send-return effect but has no typed
        // insert `EffectKind`, so the insert path rejects it.
        assert!(matches!(
            effect_kind_from_dsl("bit_crush", &[]),
            Err(EffectBuildError::UnknownKind(_))
        ));
        assert!(matches!(
            effect_kind_from_dsl("nonsense", &[]),
            Err(EffectBuildError::UnknownKind(_))
        ));
    }

    #[test]
    fn effect_kind_from_dsl_rejects_unknown_param() {
        match effect_kind_from_dsl("reverb", &[("wobble", 1.0)]) {
            Err(EffectBuildError::UnknownParam { kind, param }) => {
                assert_eq!(kind, "reverb");
                assert_eq!(param, "wobble");
            }
            other => panic!("expected UnknownParam, got {other:?}"),
        }
    }
}
