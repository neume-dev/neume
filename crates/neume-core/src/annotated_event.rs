//! A MidiEvent enriched with articulation and sample-bank metadata.
//!
//! `AnnotatedMidiEvent` is the structural subsumption target for
//! foreign DSLs whose notation carries information that `MidiEvent`
//! alone can't represent: Lilypond articulations (`>`, `^`, `.`,
//! `_`, `~`, `(`, `)`, ...), ABC ornaments (`!trill!`, `!turn!`),
//! MusicXML `<notations>` children, and Tidal's `s "bd:3"` sample
//! references. Plain `MidiEvent` is kept `Copy` and unchanged at the
//! `neume-core` API surface; `AnnotatedMidiEvent` is the *richer*
//! event type that round-trips through bridges with non-empty
//! decoration.
//!
//! ## Conversions
//!
//! Two pure conversions sit between `MidiEvent` and `AnnotatedMidiEvent`:
//!
//! * [`AnnotatedMidiEvent::from_midi`]: embed a plain event with
//!   empty decoration and no sample reference. This is the source
//!   side of the embedding.
//! * [`AnnotatedMidiEvent::render_to_midi`]: apply the decoration's
//!   playback layers (velocity bump + duration factor) to the inner
//!   event, drop the decoration, and resolve the sample reference's
//!   pitch through a [`Resolve`]r when present. This is a lossy rendering
//!   transform: the value that an audio/MIDI renderer should receive.
//!
//! Section law (witnessed by the test `render_strips_decoration_and_keeps_carrier`):
//!
//! ```text
//! decoration(render_to_midi(e, r)) ≡ EventDecoration::empty()
//! sample(render_to_midi(e, r))     ≡ None
//! pitch(render_to_midi(e, r))      ≡ r.resolve(sample(e)).unwrap_or(pitch(e))
//! ```
//!
//! Identity law (witnessed by `from_midi_render_is_identity_when_empty`):
//!
//! ```text
//! ∀ e : MidiEvent, ∀ r : Resolve.
//!   render_to_midi(from_midi(e), r) ≡ e
//! ```

use serde::{Deserialize, Serialize};

use crate::articulation::{EventDecoration, decoration_duration_factor, decoration_velocity_bump};
use crate::event::{Event, MidiEvent};
use crate::pitch_bend::PitchBendEvent;
use crate::sample_bank::{Resolve, SampleBankRef};
use crate::source_span::SourceSpan;
use crate::ticks::Ticks;

/// MidiEvent + optional decoration + optional sample-bank reference
/// + optional pitch-bend stream.
///
/// Implements [`Event`] so it can flow through `Pattern<E>`,
/// `Voice<E>`, `Section<E>`, etc. uniformly. The serde representation
/// omits empty fields so round-trips with minimal `MidiEvent`-shaped
/// JSON cost no bytes.
///
/// The `bends` field is the structural carrier for continuous-pitch
/// automation (Tidal `~>`, Lilypond `\glissando`, ABC `~`, MusicXML
/// `<pitch-bend>`). Each [`PitchBendEvent`] in the list is anchored
/// at an absolute tick and held for `duration_ticks`. An empty list
/// means "no bend automation": the default for plain MIDI notes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotatedMidiEvent {
    /// The carrier MIDI event.
    pub event: MidiEvent,
    /// Articulation decoration; default empty.
    #[serde(default, skip_serializing_if = "EventDecoration::is_empty")]
    pub decoration: EventDecoration,
    /// Optional sample-bank reference for percussive / named-sample events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<SampleBankRef>,
    /// Optional pitch-bend stream that plays alongside the note.
    /// Renderers interleave the bends with the note-on at scheduling
    /// time. Empty by default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bends: Vec<PitchBendEvent>,
    /// Optional source-byte span pointing at the `.neu` text that
    /// produced this event. The runtime publishes the spans of
    /// currently-firing events into its snapshot so the TUI can paint
    /// a strudel-style "now playing" highlight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_span: Option<SourceSpan>,
}

impl AnnotatedMidiEvent {
    /// Embed a plain MidiEvent: empty decoration, no sample reference,
    /// no bends.
    #[must_use]
    pub const fn from_midi(event: MidiEvent) -> Self {
        Self {
            event,
            decoration: EventDecoration::empty(),
            sample: None,
            bends: Vec::new(),
            source_span: None,
        }
    }

    /// Construct from carrier, decoration, and sample fields. `bends`
    /// initialises empty; attach via [`Self::with_bends`]. The
    /// source-span field defaults to `None`; attach via
    /// [`Self::with_source_span`].
    #[must_use]
    pub const fn new(
        event: MidiEvent,
        decoration: EventDecoration,
        sample: Option<SampleBankRef>,
    ) -> Self {
        Self {
            event,
            decoration,
            sample,
            bends: Vec::new(),
            source_span: None,
        }
    }

    /// Builder: attach a source-byte span.
    #[must_use]
    pub fn with_source_span(mut self, span: SourceSpan) -> Self {
        self.source_span = Some(span);
        self
    }

    /// Builder: attach a decoration.
    #[must_use]
    pub fn with_decoration(mut self, decoration: EventDecoration) -> Self {
        self.decoration = decoration;
        self
    }

    /// Builder: attach a sample reference.
    #[must_use]
    pub fn with_sample(mut self, sample: SampleBankRef) -> Self {
        self.sample = Some(sample);
        self
    }

    /// Builder: attach a pitch-bend stream.
    #[must_use]
    pub fn with_bends(mut self, bends: Vec<PitchBendEvent>) -> Self {
        self.bends = bends;
        self
    }

    /// Builder: attach a single glide from `from` to `to` semitones
    /// over the event's duration. Convenience for Tidal `~>` and
    /// Lilypond `\glissando` translations.
    #[must_use]
    pub fn with_glide(
        mut self,
        from_semitones: f32,
        to_semitones: f32,
        bend_range: f32,
        steps: u32,
    ) -> Self {
        self.bends = PitchBendEvent::glide(
            self.event.start_tick(),
            self.event.duration_ticks(),
            from_semitones,
            to_semitones,
            bend_range,
            steps,
            self.event.channel(),
        );
        self
    }

    /// Render to a plain MidiEvent: apply the decoration's playback
    /// layers, drop the decoration, and resolve the sample reference's
    /// pitch through `resolver` when present.
    ///
    /// Pitch: `resolver.resolve(sample) ∪ event.pitch` (left-biased on
    /// the resolver's `Some` result).
    ///
    /// Velocity: `clamp_1_127(event.velocity + bump)` where `bump`
    /// is `decoration_velocity_bump(&decoration)`.
    ///
    /// Duration: `(event.duration_ticks as f64 * factor).round() as Ticks`,
    /// clamped to non-negative, where `factor` is
    /// `decoration_duration_factor(&decoration)`.
    #[must_use]
    pub fn render_to_midi<R: Resolve + ?Sized>(&self, resolver: &R) -> MidiEvent {
        let pitch = self
            .sample
            .as_ref()
            .and_then(|s| resolver.resolve(s))
            .unwrap_or(self.event.pitch());

        let bump = decoration_velocity_bump(&self.decoration);
        let raw_vel = i32::from(self.event.velocity()).saturating_add(bump);
        let velocity = raw_vel.clamp(1, 127) as u8;

        let factor = decoration_duration_factor(&self.decoration);
        let raw_dur = (self.event.duration_ticks() as f64 * factor).round() as i64;
        let duration_ticks = raw_dur.max(0);

        self.event
            .with_duration_ticks(duration_ticks)
            .with_pitch(pitch)
            .with_velocity(velocity)
    }
}

impl Event for AnnotatedMidiEvent {
    fn start_tick(&self) -> Ticks {
        self.event.start_tick()
    }

    fn duration_ticks(&self) -> Ticks {
        self.event.duration_ticks()
    }

    fn shift(&self, ticks: Ticks) -> Self {
        Self {
            event: Event::shift(&self.event, ticks),
            decoration: self.decoration.clone(),
            sample: self.sample.clone(),
            bends: self.bends.iter().map(|b| Event::shift(b, ticks)).collect(),
            source_span: self.source_span,
        }
    }

    fn with_timing(&self, start_tick: Ticks, duration_ticks: Ticks) -> Self {
        let delta = start_tick.max(0) - self.event.start_tick();
        Self {
            event: Event::with_timing(&self.event, start_tick, duration_ticks),
            decoration: self.decoration.clone(),
            sample: self.sample.clone(),
            bends: self
                .bends
                .iter()
                .map(|bend| Event::shift(bend, delta))
                .collect(),
            source_span: self.source_span,
        }
    }

    fn event_sort_name() -> &'static str {
        "AnnotatedMidiEvent"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::articulation::{Articulation, EventDecoration};
    use crate::sample_bank::GeneralMidiDrumResolver;
    use crate::ticks::QUARTER;

    fn base_event() -> MidiEvent {
        MidiEvent::new(0, QUARTER, 60, 80, 0).unwrap()
    }

    #[test]
    fn with_timing_retimes_carrier_and_preserves_relative_bends() {
        let annotated = AnnotatedMidiEvent::from_midi(base_event())
            .with_bends(vec![PitchBendEvent::new(120, 60, 1024, 0).unwrap()]);
        let retimed = Event::with_timing(&annotated, 480, 960);
        assert_eq!(retimed.start_tick(), 480);
        assert_eq!(retimed.duration_ticks(), 960);
        assert_eq!(retimed.bends[0].start_tick(), 600);
        assert_eq!(retimed.bends[0].duration_ticks(), 60);
    }

    /// Identity law: embedding a MidiEvent with empty decoration and
    /// no sample reference, then rendering, recovers the original.
    #[test]
    fn from_midi_render_is_identity_when_empty() {
        let e = base_event();
        let a = AnnotatedMidiEvent::from_midi(e);
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        assert_eq!(rendered, e);
    }

    /// Section law (the put side): rendering strips decoration and
    /// sample reference; pitch is resolved when present.
    #[test]
    fn render_strips_decoration_and_keeps_carrier() {
        let e = base_event();
        let a = AnnotatedMidiEvent::from_midi(e)
            .with_decoration(EventDecoration::from_articulations([Articulation::Accent]));
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        // Accent: velocity bump +20.
        assert_eq!(rendered.velocity(), 100);
        // Duration unchanged (Accent has factor 1.0).
        assert_eq!(rendered.duration_ticks(), e.duration_ticks());
        // Pitch unchanged (no sample reference).
        assert_eq!(rendered.pitch(), e.pitch());
    }

    #[test]
    fn staccato_halves_duration() {
        let e = base_event();
        let a = AnnotatedMidiEvent::from_midi(e).with_decoration(
            EventDecoration::from_articulations([Articulation::Staccato]),
        );
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        assert_eq!(rendered.duration_ticks(), e.duration_ticks() / 2);
    }

    #[test]
    fn velocity_bump_clamps_to_127() {
        let e = MidiEvent::new(0, QUARTER, 60, 120, 0).unwrap();
        let a = AnnotatedMidiEvent::from_midi(e).with_decoration(
            EventDecoration::from_articulations([Articulation::Accent, Articulation::Marcato]),
        );
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        // 120 + 20 + 30 = 170 → clamped to 127.
        assert_eq!(rendered.velocity(), 127);
    }

    #[test]
    fn sample_ref_resolves_to_drum_pitch() {
        let e = base_event(); // pitch 60
        let a =
            AnnotatedMidiEvent::from_midi(e).with_sample(SampleBankRef::new("dirt-samples", "bd"));
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        // GM Channel-10 kick = 36.
        assert_eq!(rendered.pitch(), 36);
    }

    #[test]
    fn sample_ref_falls_back_to_event_pitch_when_unresolved() {
        let e = base_event();
        let a = AnnotatedMidiEvent::from_midi(e)
            .with_sample(SampleBankRef::new("dirt-samples", "weird_unknown"));
        let rendered = a.render_to_midi(&GeneralMidiDrumResolver);
        assert_eq!(rendered.pitch(), e.pitch());
    }

    #[test]
    fn shift_preserves_decoration_and_sample() {
        let a = AnnotatedMidiEvent::from_midi(base_event())
            .with_decoration(EventDecoration::from_articulations([Articulation::Tenuto]))
            .with_sample(SampleBankRef::new("dirt-samples", "sn"));
        let shifted = Event::shift(&a, QUARTER);
        assert_eq!(shifted.event.start_tick(), QUARTER);
        assert_eq!(shifted.decoration, a.decoration);
        assert_eq!(shifted.sample, a.sample);
    }

    #[test]
    fn empty_annotated_round_trips_to_compact_json() {
        let a = AnnotatedMidiEvent::from_midi(base_event());
        let j = serde_json::to_string(&a).unwrap();
        // Empty decoration + None sample are omitted by skip_serializing_if.
        assert!(!j.contains("decoration"), "got: {j}");
        assert!(!j.contains("sample"), "got: {j}");
    }

    #[test]
    fn from_midi_starts_with_empty_bend_list() {
        let a = AnnotatedMidiEvent::from_midi(base_event());
        assert!(a.bends.is_empty());
    }

    #[test]
    fn with_glide_populates_bends_across_event_duration() {
        // 8-step glide from 0 to 2 semitones over a quarter-note event.
        let a = AnnotatedMidiEvent::from_midi(base_event()).with_glide(0.0, 2.0, 2.0, 8);
        assert_eq!(a.bends.len(), 8);
        // First bend value at 0, last at MAX_BEND.
        assert_eq!(a.bends[0].value(), 0);
        assert_eq!(a.bends[7].value(), PitchBendEvent::MAX_BEND);
        // First bend's start_tick matches the host event.
        assert_eq!(a.bends[0].start_tick(), base_event().start_tick());
    }

    #[test]
    fn shift_propagates_to_attached_bends() {
        let a = AnnotatedMidiEvent::from_midi(base_event()).with_glide(0.0, 2.0, 2.0, 4);
        let shifted = Event::shift(&a, QUARTER);
        assert_eq!(shifted.event.start_tick(), QUARTER);
        // Every bend shifted by the same delta.
        for (orig, new) in a.bends.iter().zip(shifted.bends.iter()) {
            assert_eq!(new.start_tick() - orig.start_tick(), QUARTER);
        }
    }

    #[test]
    fn pattern_of_annotated_events_with_bends_survives_clone_serde() {
        use crate::pattern::Pattern;
        // Build a 4-note pattern; every note carries a glide bend
        // up by 1 semitone over its duration.
        let events: Vec<AnnotatedMidiEvent> = (0..4)
            .map(|i| {
                AnnotatedMidiEvent::from_midi(
                    MidiEvent::new(
                        i64::from(i) * QUARTER,
                        QUARTER,
                        60 + u8::try_from(i).unwrap(),
                        100,
                        0,
                    )
                    .unwrap(),
                )
                .with_glide(0.0, 1.0, 2.0, 4)
            })
            .collect();
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events(events.clone(), "g");
        // Every event has 4 bends, each event's bends start at the event's start_tick.
        for (i, ev) in pat.events().iter().enumerate() {
            assert_eq!(ev.bends.len(), 4);
            assert_eq!(
                ev.bends[0].start_tick(),
                i64::try_from(i).unwrap() * QUARTER
            );
            // Bends are sequential within the event's span.
            for win in ev.bends.windows(2) {
                assert!(win[1].start_tick() >= win[0].start_tick());
            }
        }
        // Round-trip through serde.
        let j = serde_json::to_string(&pat).unwrap();
        let q: Pattern<AnnotatedMidiEvent> = serde_json::from_str(&j).unwrap();
        assert_eq!(pat, q);
    }

    #[test]
    fn empty_bends_omit_from_serialised_output() {
        let a = AnnotatedMidiEvent::from_midi(base_event());
        let j = serde_json::to_string(&a).unwrap();
        assert!(!j.contains("bends"), "got: {j}");
    }

    #[test]
    fn non_empty_bends_round_trip_through_serde() {
        let a = AnnotatedMidiEvent::from_midi(base_event()).with_glide(-1.0, 1.0, 2.0, 4);
        let j = serde_json::to_string(&a).unwrap();
        assert!(j.contains("bends"));
        let q: AnnotatedMidiEvent = serde_json::from_str(&j).unwrap();
        assert_eq!(a, q);
    }

    #[test]
    fn non_empty_annotated_serialises_full_record() {
        let a = AnnotatedMidiEvent::from_midi(base_event())
            .with_decoration(EventDecoration::from_articulations([Articulation::Accent]))
            .with_sample(SampleBankRef::new("dirt-samples", "bd"));
        let j = serde_json::to_string(&a).unwrap();
        assert!(j.contains("decoration"));
        assert!(j.contains("sample"));
        let round: AnnotatedMidiEvent = serde_json::from_str(&j).unwrap();
        assert_eq!(round, a);
    }
}
