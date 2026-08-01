use panproto_gat::Name;
use panproto_schema::{Schema, SchemaBuilder};

use super::{BendData, ImportError, NoteData, ScoreData};

pub(crate) const SCORE_ROOT: &str = "import.score";
pub(crate) const SCL_ROOT: &str = "import.scl";

pub(crate) fn score_schema(
    format: &'static str,
    score: &ScoreData,
    source: &[u8],
) -> Result<Schema, ImportError> {
    let protocol = neume_core::schema::neume_core_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex(SCORE_ROOT, "score_import", None)?
        .entry(SCORE_ROOT)
        .constraint(SCORE_ROOT, "format", format)
        .constraint(SCORE_ROOT, "ppq", "480")
        .constraint(SCORE_ROOT, "title", &score.title)
        .constraint(SCORE_ROOT, "bpm", &score.bpm.to_string())
        .constraint(
            SCORE_ROOT,
            "meter_beats",
            &score.meter.beats_per_bar.to_string(),
        )
        .constraint(SCORE_ROOT, "meter_unit", &score.meter.beat_unit.to_string())
        .constraint(SCORE_ROOT, "extent", &score.extent.to_string())
        .constraint(SCORE_ROOT, "source_hex", &hex_encode(source));

    for (segment_index, segment) in score.timeline.iter().enumerate() {
        let segment_id = format!("import.timeline.{segment_index}");
        builder = builder.vertex(&segment_id, "timeline_segment", None)?;
        builder = builder.edge(
            SCORE_ROOT,
            &segment_id,
            "timeline_segment",
            Some("timeline_segment"),
        )?;
        for (key, value) in [
            ("index", segment_index.to_string()),
            ("start_tick", segment.start.to_string()),
            ("end_tick", segment.end.to_string()),
            ("bpm", segment.bpm.to_string()),
            ("meter_beats", segment.meter.beats_per_bar.to_string()),
            ("meter_unit", segment.meter.beat_unit.to_string()),
        ] {
            builder = builder.constraint(&segment_id, key, &value);
        }
    }

    for (voice_index, voice) in score.voices.iter().enumerate() {
        let voice_id = format!("import.voice.{voice_index}");
        builder = builder.vertex(&voice_id, "voice", None)?;
        builder = builder.edge(SCORE_ROOT, &voice_id, "voice", Some("voice"))?;
        builder = builder.constraint(&voice_id, "index", &voice_index.to_string());
        builder = builder.constraint(&voice_id, "name", &voice.name);

        for (event_index, note) in voice.notes.iter().enumerate() {
            let note_id = format!("{voice_id}.note.{event_index}");
            builder = builder.vertex(&note_id, "midi_event", None)?;
            builder = builder.edge(&voice_id, &note_id, "event", Some("note"))?;
            builder = encode_note(builder, &note_id, event_index, *note);
        }
        for (event_index, bend) in voice.bends.iter().enumerate() {
            let bend_id = format!("{voice_id}.bend.{event_index}");
            builder = builder.vertex(&bend_id, "pitch_bend_event", None)?;
            builder = builder.edge(&voice_id, &bend_id, "event", Some("pitch_bend"))?;
            builder = encode_bend(builder, &bend_id, event_index, *bend);
        }
    }
    builder.build().map_err(ImportError::from)
}

fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(DIGITS[usize::from(byte >> 4)]));
        output.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    output
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn emit_score_source(
    schema: &Schema,
    expected_format: &str,
) -> Result<Vec<u8>, ImportError> {
    let root = Name::from(SCORE_ROOT);
    let format = constraint(schema, &root, "format")
        .ok_or_else(|| ImportError::invalid("schema", "score schema lacks a format"))?;
    if schema.protocol != "neume_core" || format != expected_format {
        return Err(ImportError::invalid(
            "schema",
            format!("expected {expected_format} score schema, found `{format}`"),
        ));
    }
    let encoded = constraint(schema, &root, "source_hex")
        .ok_or_else(|| ImportError::invalid("schema", "score schema lacks source complement"))?;
    if encoded.len() % 2 != 0 {
        return Err(ImportError::invalid(
            "schema",
            "score source complement has an odd hexadecimal length",
        ));
    }
    encoded
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let high = hex_value(pair[0])
                .ok_or_else(|| ImportError::invalid("schema", "invalid hexadecimal complement"))?;
            let low = hex_value(pair[1])
                .ok_or_else(|| ImportError::invalid("schema", "invalid hexadecimal complement"))?;
            Ok((high << 4) | low)
        })
        .collect()
}

fn encode_note(
    mut builder: SchemaBuilder,
    id: &str,
    index: usize,
    note: NoteData,
) -> SchemaBuilder {
    for (key, value) in [
        ("index", index.to_string()),
        ("start_tick", note.start.to_string()),
        ("duration_ticks", note.duration.to_string()),
        ("pitch", note.pitch.to_string()),
        ("velocity", note.velocity.to_string()),
        ("channel", note.channel.to_string()),
    ] {
        builder = builder.constraint(id, key, &value);
    }
    builder
}

fn encode_bend(
    mut builder: SchemaBuilder,
    id: &str,
    index: usize,
    bend: BendData,
) -> SchemaBuilder {
    for (key, value) in [
        ("index", index.to_string()),
        ("start_tick", bend.start.to_string()),
        ("duration_ticks", bend.duration.to_string()),
        ("value", bend.value.to_string()),
        ("channel", bend.channel.to_string()),
    ] {
        builder = builder.constraint(id, key, &value);
    }
    builder
}

pub(crate) fn constraint<'a>(schema: &'a Schema, vertex: &Name, sort: &str) -> Option<&'a str> {
    schema
        .constraints
        .get(vertex)?
        .iter()
        .find_map(|value| (value.sort.as_ref() == sort).then_some(value.value.as_str()))
}

pub(crate) fn parse_value<T>(schema: &Schema, vertex: &Name, sort: &str) -> Result<T, ImportError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    let raw = constraint(schema, vertex, sort)
        .ok_or_else(|| ImportError::invalid("schema", format!("{vertex} lacks `{sort}`")))?;
    raw.parse::<T>().map_err(|error| {
        ImportError::invalid(
            "schema",
            format!("{vertex} has invalid `{sort}` value `{raw}`: {error}"),
        )
    })
}
