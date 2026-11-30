//! Bridges from dedicated score-import schemas to validated core patterns.

use panproto_gat::Name;
use panproto_schema::Schema;

use crate::ImportError;
use crate::importers::schema::{SCORE_ROOT, constraint, parse_value};
use neume_core::{
    Meter, MidiEvent, Pattern, PitchBendEvent, TickRange, TimelineMeter, TimelineSegment,
};

/// One named score voice with its note and pitch-bend streams.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedVoice {
    /// Track, part, or MusicXML voice name.
    pub name: String,
    /// Validated note pattern on the canonical 480 PPQ timeline.
    pub notes: Pattern<MidiEvent>,
    /// Pitch-bend updates and spans associated with the voice.
    pub pitch_bends: Pattern<PitchBendEvent>,
}

/// A score decoded from a foreign file format.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedScore {
    /// Work or conductor title, when present.
    pub title: String,
    /// Imported voices in source order.
    pub voices: Vec<ImportedVoice>,
    /// Canonical timeline resolution used by the imported patterns.
    pub ppq: u32,
    /// Ambient tempo in beats per minute.
    pub bpm: f64,
    /// Ambient time signature.
    pub meter: Meter,
    /// Explicit score duration including trailing silence.
    pub extent: i64,
    /// Mid-score meter and tempo changes.
    pub timeline: TimelineMeter,
}

fn decode_score(schema: &Schema, expected_format: &str) -> Result<ImportedScore, ImportError> {
    let root = Name::from(SCORE_ROOT);
    let format = constraint(schema, &root, "format")
        .ok_or_else(|| ImportError::invalid("schema", "score schema lacks a format"))?;
    if schema.protocol != "neume_core" || format != expected_format {
        return Err(ImportError::invalid(
            "schema",
            format!("expected {expected_format} score schema, found `{format}`"),
        ));
    }
    let ppq = parse_value(schema, &root, "ppq")?;
    let title = constraint(schema, &root, "title")
        .unwrap_or_default()
        .to_owned();
    let bpm: f64 = parse_value(schema, &root, "bpm")?;
    let meter = Meter::new(
        parse_value(schema, &root, "meter_beats")?,
        parse_value(schema, &root, "meter_unit")?,
    );
    if !bpm.is_finite() || bpm <= 0.0 || meter.beats_per_bar == 0 || meter.beat_unit == 0 {
        return Err(ImportError::invalid(
            "schema",
            "score tempo and meter must be positive",
        ));
    }
    let extent = parse_value(schema, &root, "extent")?;
    if extent < 0 {
        return Err(ImportError::invalid(
            "schema",
            "score extent must be non-negative",
        ));
    }
    let mut timeline_vertices: Vec<(&Name, usize)> = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "timeline_segment")
        .map(|vertex| Ok((&vertex.id, parse_value(schema, &vertex.id, "index")?)))
        .collect::<Result<_, ImportError>>()?;
    timeline_vertices.sort_by_key(|(_, index)| *index);
    let timeline = TimelineMeter::from_segments(
        timeline_vertices
            .into_iter()
            .map(|(id, _)| {
                let start = parse_value(schema, id, "start_tick")?;
                let end = parse_value(schema, id, "end_tick")?;
                let meter = Meter::new(
                    parse_value(schema, id, "meter_beats")?,
                    parse_value(schema, id, "meter_unit")?,
                );
                let bpm: f64 = parse_value(schema, id, "bpm")?;
                if start < 0
                    || end <= start
                    || end > extent
                    || meter.beats_per_bar == 0
                    || meter.beat_unit == 0
                    || !bpm.is_finite()
                    || bpm <= 0.0
                {
                    return Err(ImportError::invalid(
                        "schema",
                        "timeline segment is outside score extent or has invalid meter or tempo",
                    ));
                }
                Ok(TimelineSegment::new(TickRange::new(start, end), meter, bpm))
            })
            .collect::<Result<Vec<_>, ImportError>>()?,
    )
    .map_err(|error| ImportError::invalid("schema", error.to_string()))?;
    let mut voice_vertices: Vec<(&Name, usize)> = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "voice")
        .map(|vertex| Ok((&vertex.id, parse_value(schema, &vertex.id, "index")?)))
        .collect::<Result<_, ImportError>>()?;
    voice_vertices.sort_by_key(|(_, index)| *index);

    let mut voices = Vec::with_capacity(voice_vertices.len());
    for (voice_id, _) in voice_vertices {
        let name = constraint(schema, voice_id, "name")
            .unwrap_or("imported voice")
            .to_owned();
        let prefix = format!("{voice_id}.");
        let mut note_vertices: Vec<(&Name, usize)> = schema
            .vertices
            .values()
            .filter(|vertex| {
                vertex.kind.as_ref() == "midi_event" && vertex.id.as_ref().starts_with(&prefix)
            })
            .map(|vertex| Ok((&vertex.id, parse_value(schema, &vertex.id, "index")?)))
            .collect::<Result<_, ImportError>>()?;
        note_vertices.sort_by_key(|(_, index)| *index);
        let notes = note_vertices
            .into_iter()
            .map(|(id, _)| {
                MidiEvent::new(
                    parse_value(schema, id, "start_tick")?,
                    parse_value(schema, id, "duration_ticks")?,
                    parse_value(schema, id, "pitch")?,
                    parse_value(schema, id, "velocity")?,
                    parse_value(schema, id, "channel")?,
                )
                .map_err(ImportError::from)
            })
            .collect::<Result<Vec<_>, ImportError>>()?;

        let mut bend_vertices: Vec<(&Name, usize)> = schema
            .vertices
            .values()
            .filter(|vertex| {
                vertex.kind.as_ref() == "pitch_bend_event"
                    && vertex.id.as_ref().starts_with(&prefix)
            })
            .map(|vertex| Ok((&vertex.id, parse_value(schema, &vertex.id, "index")?)))
            .collect::<Result<_, ImportError>>()?;
        bend_vertices.sort_by_key(|(_, index)| *index);
        let bends = bend_vertices
            .into_iter()
            .map(|(id, _)| {
                PitchBendEvent::new(
                    parse_value(schema, id, "start_tick")?,
                    parse_value(schema, id, "duration_ticks")?,
                    parse_value(schema, id, "value")?,
                    parse_value(schema, id, "channel")?,
                )
                .map_err(ImportError::from)
            })
            .collect::<Result<Vec<_>, ImportError>>()?;

        voices.push(ImportedVoice {
            name: name.clone(),
            notes: Pattern::from_events(notes, name.clone()),
            pitch_bends: Pattern::from_events(bends, name),
        });
    }
    Ok(ImportedScore {
        title,
        voices,
        ppq,
        bpm,
        meter,
        extent,
        timeline,
    })
}

/// Recover note and bend patterns from a MusicXML import schema.
pub fn musicxml_to_pattern(schema: &Schema) -> Result<ImportedScore, ImportError> {
    decode_score(schema, "musicxml")
}

/// Recover track note and bend patterns from an SMF import schema.
pub fn smf_to_patterns(schema: &Schema) -> Result<ImportedScore, ImportError> {
    decode_score(schema, "smf")
}
