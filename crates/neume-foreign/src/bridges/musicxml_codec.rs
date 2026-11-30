//! Concrete MusicXML codec for the structural notation projection.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::str::FromStr;

use neume_structure::EntityId;
use neume_tonal::{
    Accidental, AlteredDegree, ChordExtension, DegreeAlteration, DegreeNumber, DiatonicLetter,
    ExtensionLevel, SeventhQuality, SpelledPitchClass, Suspension, TonalChord, TonalChordBuilder,
    TriadQuality,
};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

use super::musicxml_structural::{
    MusicXmlNotationLimit, MusicXmlRoundTripAudit, NotationHarmony, NotationVoice,
    StructuralMusicXmlError, StructuralMusicXmlImport, StructuralMusicXmlProjection,
};

const NEUME_NAMESPACE: &str = "https://neume.dev/ns/structural-musicxml/1";

fn xml_error(error: &impl ToString) -> StructuralMusicXmlError {
    StructuralMusicXmlError::Xml(error.to_string())
}

fn invalid(message: impl Into<String>) -> StructuralMusicXmlError {
    StructuralMusicXmlError::InvalidDocument(message.into())
}

fn local_name(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}

fn attr(
    start: &BytesStart<'_>,
    key: &[u8],
    decoder: quick_xml::encoding::Decoder,
) -> Result<Option<String>, StructuralMusicXmlError> {
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| xml_error(&error))?;
        if local_name(attribute.key.as_ref()) == key {
            return attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
                .map(|value| Some(value.into_owned()))
                .map_err(|error| xml_error(&error));
        }
    }
    Ok(None)
}

fn start(writer: &mut Writer<Vec<u8>>, tag: &str) -> Result<(), StructuralMusicXmlError> {
    writer
        .write_event(Event::Start(BytesStart::new(tag)))
        .map_err(|error| xml_error(&error))
}

fn end(writer: &mut Writer<Vec<u8>>, tag: &str) -> Result<(), StructuralMusicXmlError> {
    writer
        .write_event(Event::End(BytesEnd::new(tag)))
        .map_err(|error| xml_error(&error))
}

fn text_element(
    writer: &mut Writer<Vec<u8>>,
    tag: &str,
    value: impl AsRef<str>,
) -> Result<(), StructuralMusicXmlError> {
    start(writer, tag)?;
    writer
        .write_event(Event::Text(BytesText::new(value.as_ref())))
        .map_err(|error| xml_error(&error))?;
    end(writer, tag)
}

fn write_pitch(
    writer: &mut Writer<Vec<u8>>,
    container: &str,
    prefix: &str,
    pitch: SpelledPitchClass,
) -> Result<(), StructuralMusicXmlError> {
    start(writer, container)?;
    text_element(
        writer,
        &format!("{prefix}-step"),
        pitch.letter().to_string(),
    )?;
    if pitch.accidental() != Accidental::Natural {
        text_element(
            writer,
            &format!("{prefix}-alter"),
            pitch.accidental().semitones().to_string(),
        )?;
    }
    end(writer, container)
}

fn triad_name(quality: TriadQuality) -> &'static str {
    match quality {
        TriadQuality::Major => "major",
        TriadQuality::Minor => "minor",
        TriadQuality::Diminished => "diminished",
        TriadQuality::Augmented => "augmented",
        TriadQuality::Power => "power",
    }
}

fn extension_name(extension: Option<ChordExtension>) -> &'static str {
    match extension {
        None => "none",
        Some(ChordExtension::Sixth) => "sixth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Seventh,
            seventh: SeventhQuality::Diminished,
        }) => "diminished-seventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Seventh,
            seventh: SeventhQuality::Minor,
        }) => "minor-seventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Seventh,
            seventh: SeventhQuality::Major,
        }) => "major-seventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Ninth,
            seventh: SeventhQuality::Diminished,
        }) => "diminished-ninth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Ninth,
            seventh: SeventhQuality::Minor,
        }) => "minor-ninth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Ninth,
            seventh: SeventhQuality::Major,
        }) => "major-ninth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Eleventh,
            seventh: SeventhQuality::Diminished,
        }) => "diminished-eleventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Eleventh,
            seventh: SeventhQuality::Minor,
        }) => "minor-eleventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Eleventh,
            seventh: SeventhQuality::Major,
        }) => "major-eleventh",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Thirteenth,
            seventh: SeventhQuality::Diminished,
        }) => "diminished-thirteenth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Thirteenth,
            seventh: SeventhQuality::Minor,
        }) => "minor-thirteenth",
        Some(ChordExtension::Stacked {
            level: ExtensionLevel::Thirteenth,
            seventh: SeventhQuality::Major,
        }) => "major-thirteenth",
    }
}

fn musicxml_kind(chord: &TonalChord) -> &'static str {
    match (chord.quality(), chord.extension()) {
        (TriadQuality::Major, None) => "major",
        (TriadQuality::Minor, None) => "minor",
        (TriadQuality::Diminished, None) => "diminished",
        (TriadQuality::Augmented, None) => "augmented",
        (TriadQuality::Power, None) => "power",
        (TriadQuality::Minor, Some(ChordExtension::Sixth)) => "minor-sixth",
        (_, Some(ChordExtension::Sixth)) => "major-sixth",
        (
            TriadQuality::Diminished,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                seventh: SeventhQuality::Diminished,
            }),
        ) => "diminished-seventh",
        (
            TriadQuality::Minor,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                seventh: SeventhQuality::Major,
            }),
        ) => "major-minor",
        (
            _,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                seventh: SeventhQuality::Major,
            }),
        ) => "major-seventh",
        (
            TriadQuality::Minor,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                seventh: SeventhQuality::Minor,
            }),
        ) => "minor-seventh",
        (
            TriadQuality::Diminished,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                seventh: SeventhQuality::Minor,
            }),
        ) => "half-diminished",
        (
            _,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Seventh,
                ..
            }),
        ) => "dominant",
        (
            TriadQuality::Minor,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Ninth,
                ..
            }),
        ) => "minor-ninth",
        (
            TriadQuality::Major,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Ninth,
                seventh: SeventhQuality::Major,
            }),
        ) => "major-ninth",
        (
            _,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Ninth,
                ..
            }),
        ) => "dominant-ninth",
        (
            _,
            Some(ChordExtension::Stacked {
                level: ExtensionLevel::Eleventh,
                ..
            }),
        ) => "dominant-11th",
        (_, Some(ChordExtension::Stacked { .. })) => "dominant-13th",
    }
}

fn write_kind(
    writer: &mut Writer<Vec<u8>>,
    chord: &TonalChord,
) -> Result<(), StructuralMusicXmlError> {
    let mut kind = BytesStart::new("kind");
    kind.push_attribute(("neume:triad", triad_name(chord.quality())));
    kind.push_attribute(("neume:extension", extension_name(chord.extension())));
    writer
        .write_event(Event::Start(kind))
        .map_err(|error| xml_error(&error))?;
    writer
        .write_event(Event::Text(BytesText::new(musicxml_kind(chord))))
        .map_err(|error| xml_error(&error))?;
    end(writer, "kind")
}

fn write_degree(
    writer: &mut Writer<Vec<u8>>,
    number: u8,
    alteration: i8,
    kind: &str,
    musicxml_type: &str,
) -> Result<(), StructuralMusicXmlError> {
    let mut degree = BytesStart::new("degree");
    degree.push_attribute(("neume:modifier", kind));
    writer
        .write_event(Event::Start(degree))
        .map_err(|error| xml_error(&error))?;
    text_element(writer, "degree-value", number.to_string())?;
    text_element(writer, "degree-alter", alteration.to_string())?;
    text_element(writer, "degree-type", musicxml_type)?;
    end(writer, "degree")
}

fn write_harmony(
    writer: &mut Writer<Vec<u8>>,
    harmony: &NotationHarmony,
) -> Result<(), StructuralMusicXmlError> {
    let entity = harmony.entity().to_string();
    let voice = harmony.voice().to_string();
    let mut tag = BytesStart::new("harmony");
    tag.push_attribute(("neume:entity-id", entity.as_str()));
    tag.push_attribute(("neume:voice-id", voice.as_str()));
    writer
        .write_event(Event::Start(tag))
        .map_err(|error| xml_error(&error))?;
    text_element(writer, "offset", harmony.onset().to_string())?;
    write_pitch(writer, "root", "root", harmony.chord().root())?;
    write_kind(writer, harmony.chord())?;
    if let Some(bass) = harmony.chord().bass() {
        write_pitch(writer, "bass", "bass", bass)?;
    }
    for (number, alteration) in harmony.chord().alterations() {
        write_degree(
            writer,
            number.get(),
            alteration.semitones(),
            "alter",
            "alter",
        )?;
    }
    for number in harmony.chord().omissions() {
        write_degree(writer, number.get(), 0, "omit", "subtract")?;
    }
    for degree in harmony.chord().added_tones() {
        write_degree(
            writer,
            degree.number().get(),
            degree.alteration().semitones(),
            "add",
            "add",
        )?;
    }
    for suspension in harmony.chord().suspensions() {
        let number = match suspension {
            Suspension::Second => 2,
            Suspension::Fourth => 4,
        };
        write_degree(writer, number, 0, "suspend", "add")?;
    }
    end(writer, "harmony")
}

/// Emit the typed structural projection as MusicXML 4.0.
///
/// Harmony is emitted as explicit `<harmony>` structure. The codec never
/// materializes or inspects coincident MIDI notes.
pub fn emit_structural_musicxml(
    projection: &StructuralMusicXmlProjection,
) -> Result<Vec<u8>, StructuralMusicXmlError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|error| xml_error(&error))?;
    let mut score = BytesStart::new("score-partwise");
    score.push_attribute(("version", "4.0"));
    score.push_attribute(("xmlns:neume", NEUME_NAMESPACE));
    writer
        .write_event(Event::Start(score))
        .map_err(|error| xml_error(&error))?;
    start(&mut writer, "part-list")?;
    for voice in projection.voices() {
        let entity = voice.entity().to_string();
        let mut part = BytesStart::new("score-part");
        part.push_attribute(("id", voice.part_id()));
        part.push_attribute(("neume:entity-id", entity.as_str()));
        writer
            .write_event(Event::Start(part))
            .map_err(|error| xml_error(&error))?;
        text_element(&mut writer, "part-name", voice.name())?;
        end(&mut writer, "score-part")?;
    }
    end(&mut writer, "part-list")?;
    for voice in projection.voices() {
        let entity = voice.entity().to_string();
        let mut part = BytesStart::new("part");
        part.push_attribute(("id", voice.part_id()));
        part.push_attribute(("neume:entity-id", entity.as_str()));
        writer
            .write_event(Event::Start(part))
            .map_err(|error| xml_error(&error))?;
        let mut measure = BytesStart::new("measure");
        measure.push_attribute(("number", "1"));
        writer
            .write_event(Event::Start(measure))
            .map_err(|error| xml_error(&error))?;
        start(&mut writer, "attributes")?;
        text_element(&mut writer, "divisions", projection.divisions().to_string())?;
        end(&mut writer, "attributes")?;
        for harmony in projection
            .harmonies()
            .iter()
            .filter(|harmony| harmony.voice() == voice.entity())
        {
            write_harmony(&mut writer, harmony)?;
        }
        end(&mut writer, "measure")?;
        end(&mut writer, "part")?;
    }
    end(&mut writer, "score-partwise")?;
    Ok(writer.into_inner())
}

#[derive(Default)]
struct DegreeBuilder {
    number: Option<u8>,
    alteration: i8,
    modifier: Option<String>,
    musicxml_type: Option<String>,
}

#[derive(Default)]
struct HarmonyBuilder {
    entity: Option<EntityId>,
    voice: Option<EntityId>,
    onset: i64,
    root_step: Option<String>,
    root_alter: i8,
    bass_step: Option<String>,
    bass_alter: i8,
    triad: Option<String>,
    extension: Option<String>,
    degree: Option<DegreeBuilder>,
    degrees: Vec<DegreeBuilder>,
}

fn parse_entity(value: &str, carrier: &str) -> Result<EntityId, StructuralMusicXmlError> {
    EntityId::from_str(value).map_err(|error| invalid(format!("{carrier} identity: {error}")))
}

fn synthesize_entity(label: &str) -> EntityId {
    EntityId::from_canonical_slice(label.as_bytes())
}

fn spelling(step: Option<String>, alter: i8) -> Result<SpelledPitchClass, StructuralMusicXmlError> {
    let step = step.ok_or_else(|| invalid("harmony pitch lacks a step"))?;
    let accidental = match alter {
        -2 => Accidental::DoubleFlat,
        -1 => Accidental::Flat,
        0 => Accidental::Natural,
        1 => Accidental::Sharp,
        2 => Accidental::DoubleSharp,
        _ => {
            return Err(invalid(format!(
                "pitch alteration {alter} is outside -2..=2"
            )));
        }
    };
    let letter = match step.as_str() {
        "C" => DiatonicLetter::C,
        "D" => DiatonicLetter::D,
        "E" => DiatonicLetter::E,
        "F" => DiatonicLetter::F,
        "G" => DiatonicLetter::G,
        "A" => DiatonicLetter::A,
        "B" => DiatonicLetter::B,
        _ => return Err(invalid(format!("invalid pitch step `{step}`"))),
    };
    Ok(SpelledPitchClass::new(letter, accidental))
}

fn parse_triad(value: Option<&str>) -> Result<TriadQuality, StructuralMusicXmlError> {
    match value {
        Some("major") => Ok(TriadQuality::Major),
        Some("minor") => Ok(TriadQuality::Minor),
        Some("diminished") => Ok(TriadQuality::Diminished),
        Some("augmented") => Ok(TriadQuality::Augmented),
        Some("power") => Ok(TriadQuality::Power),
        Some(other) => Err(invalid(format!("unknown neume:triad `{other}`"))),
        None => Err(invalid("<kind> lacks neume:triad")),
    }
}

fn standard_kind(value: &str) -> Option<(&'static str, &'static str)> {
    match value {
        "major" => Some(("major", "none")),
        "minor" => Some(("minor", "none")),
        "augmented" => Some(("augmented", "none")),
        "diminished" => Some(("diminished", "none")),
        "power" => Some(("power", "none")),
        "major-sixth" => Some(("major", "sixth")),
        "minor-sixth" => Some(("minor", "sixth")),
        "dominant" => Some(("major", "minor-seventh")),
        "major-seventh" => Some(("major", "major-seventh")),
        "minor-seventh" => Some(("minor", "minor-seventh")),
        "diminished-seventh" => Some(("diminished", "diminished-seventh")),
        "augmented-seventh" => Some(("augmented", "minor-seventh")),
        "half-diminished" => Some(("diminished", "minor-seventh")),
        "major-minor" => Some(("minor", "major-seventh")),
        "dominant-ninth" => Some(("major", "minor-ninth")),
        "major-ninth" => Some(("major", "major-ninth")),
        "minor-ninth" => Some(("minor", "minor-ninth")),
        "dominant-11th" => Some(("major", "minor-eleventh")),
        "major-11th" => Some(("major", "major-eleventh")),
        "minor-11th" => Some(("minor", "minor-eleventh")),
        "dominant-13th" => Some(("major", "minor-thirteenth")),
        "major-13th" => Some(("major", "major-thirteenth")),
        "minor-13th" => Some(("minor", "minor-thirteenth")),
        _ => None,
    }
}

fn parse_extension(
    value: Option<String>,
) -> Result<Option<ChordExtension>, StructuralMusicXmlError> {
    let Some(value) = value else {
        return Err(invalid("<kind> lacks neume:extension"));
    };
    if value == "none" {
        return Ok(None);
    }
    if value == "sixth" {
        return Ok(Some(ChordExtension::Sixth));
    }
    let (seventh, level) = value
        .split_once('-')
        .ok_or_else(|| invalid(format!("unknown neume:extension `{value}`")))?;
    let seventh = match seventh {
        "diminished" => SeventhQuality::Diminished,
        "minor" => SeventhQuality::Minor,
        "major" => SeventhQuality::Major,
        _ => return Err(invalid(format!("unknown seventh quality `{seventh}`"))),
    };
    let level = match level {
        "seventh" => ExtensionLevel::Seventh,
        "ninth" => ExtensionLevel::Ninth,
        "eleventh" => ExtensionLevel::Eleventh,
        "thirteenth" => ExtensionLevel::Thirteenth,
        _ => return Err(invalid(format!("unknown extension level `{level}`"))),
    };
    Ok(Some(ChordExtension::Stacked { level, seventh }))
}

fn degree_number(value: u8) -> Result<DegreeNumber, StructuralMusicXmlError> {
    DegreeNumber::new(value)
        .map_err(|error| StructuralMusicXmlError::InvalidHarmony(error.to_string()))
}

fn degree_alteration(value: i8) -> Result<DegreeAlteration, StructuralMusicXmlError> {
    match value {
        -2 => Ok(DegreeAlteration::DoubleFlat),
        -1 => Ok(DegreeAlteration::Flat),
        0 => Ok(DegreeAlteration::Natural),
        1 => Ok(DegreeAlteration::Sharp),
        2 => Ok(DegreeAlteration::DoubleSharp),
        _ => Err(invalid(format!(
            "degree alteration {value} is outside -2..=2"
        ))),
    }
}

fn apply_degree(
    mut builder: TonalChordBuilder,
    degree: &DegreeBuilder,
) -> Result<TonalChordBuilder, StructuralMusicXmlError> {
    let number = degree_number(
        degree
            .number
            .ok_or_else(|| invalid("<degree> lacks <degree-value>"))?,
    )?;
    let alteration = degree_alteration(degree.alteration)?;
    let modifier = degree
        .modifier
        .as_deref()
        .or(degree.musicxml_type.as_deref())
        .ok_or_else(|| invalid("<degree> lacks a modifier/type"))?;
    builder = match modifier {
        "alter" => builder.alter(AlteredDegree::new(number, alteration)),
        "omit" | "subtract" => builder.omit(number),
        "add" => builder.add_tone(AlteredDegree::new(number, alteration)),
        "suspend" if number.get() == 2 => builder.suspend(Suspension::Second),
        "suspend" if number.get() == 4 => builder.suspend(Suspension::Fourth),
        "suspend" => return Err(invalid("suspension degree must be 2 or 4")),
        other => return Err(invalid(format!("unknown degree modifier `{other}`"))),
    };
    Ok(builder)
}

fn build_harmony(
    mut value: HarmonyBuilder,
    fallback_voice: EntityId,
    harmony_index: usize,
    audit: &mut MusicXmlRoundTripAudit,
) -> Result<NotationHarmony, StructuralMusicXmlError> {
    let entity = value.entity.unwrap_or_else(|| {
        audit
            .notation_limits
            .push(MusicXmlNotationLimit::MissingStableIdentity { carrier: "harmony" });
        synthesize_entity(&format!("imported-harmony-{harmony_index}"))
    });
    let root = spelling(value.root_step.take(), value.root_alter)?;
    let mut builder = TonalChord::builder(root, parse_triad(value.triad.as_deref())?);
    if let Some(extension) = parse_extension(value.extension.take())? {
        builder = builder.extension(extension);
    }
    if value.bass_step.is_some() {
        builder = builder.bass(spelling(value.bass_step.take(), value.bass_alter)?);
    }
    for degree in value.degrees {
        builder = apply_degree(builder, &degree)?;
    }
    let chord = builder
        .build()
        .map_err(|error| StructuralMusicXmlError::InvalidHarmony(error.to_string()))?;
    NotationHarmony::new(
        entity,
        value.voice.unwrap_or(fallback_voice),
        value.onset,
        chord,
    )
}

/// Parse Neume's structural MusicXML subset without inspecting note coincidence.
///
/// Files without stable Neume attributes are imported with deterministic
/// synthesized identities and an explicit notation-limit audit entry.
pub fn parse_structural_musicxml(
    bytes: &[u8],
) -> Result<StructuralMusicXmlImport, StructuralMusicXmlError> {
    let mut reader = Reader::from_reader(Cursor::new(bytes));
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut text = String::new();
    let mut divisions = None;
    let mut metadata = BTreeMap::<String, (String, Option<EntityId>)>::new();
    let mut score_part: Option<(String, Option<EntityId>)> = None;
    let mut current_part: Option<(String, EntityId)> = None;
    let mut current_harmony: Option<HarmonyBuilder> = None;
    let mut voices = Vec::new();
    let mut harmonies = Vec::new();
    let mut audit = MusicXmlRoundTripAudit::default();
    let mut seen_root = false;

    loop {
        match reader
            .read_event_into(&mut buffer)
            .map_err(|error| xml_error(&error))?
        {
            Event::Start(tag) => {
                let name = local_name(tag.name().as_ref()).to_vec();
                match name.as_slice() {
                    b"score-partwise" => seen_root = true,
                    b"score-part" => {
                        let part_id = attr(&tag, b"id", reader.decoder())?
                            .ok_or_else(|| invalid("<score-part> lacks id"))?;
                        let entity = attr(&tag, b"entity-id", reader.decoder())?
                            .map(|value| parse_entity(&value, "voice"))
                            .transpose()?;
                        score_part = Some((part_id, entity));
                    }
                    b"part" => {
                        let part_id = attr(&tag, b"id", reader.decoder())?
                            .ok_or_else(|| invalid("<part> lacks id"))?;
                        let explicit = attr(&tag, b"entity-id", reader.decoder())?
                            .map(|value| parse_entity(&value, "voice"))
                            .transpose()?;
                        let metadata_entity =
                            metadata.get(&part_id).and_then(|(_, entity)| *entity);
                        let entity = explicit.or(metadata_entity).unwrap_or_else(|| {
                            audit.notation_limits.push(
                                MusicXmlNotationLimit::MissingStableIdentity { carrier: "voice" },
                            );
                            synthesize_entity(&format!("imported-voice-{part_id}"))
                        });
                        let name = metadata
                            .get(&part_id)
                            .map_or_else(|| part_id.clone(), |(name, _)| name.clone());
                        voices.push(NotationVoice::new(entity, part_id.clone(), name)?);
                        current_part = Some((part_id, entity));
                    }
                    b"harmony" => {
                        let entity = attr(&tag, b"entity-id", reader.decoder())?
                            .map(|value| parse_entity(&value, "harmony"))
                            .transpose()?;
                        let voice = attr(&tag, b"voice-id", reader.decoder())?
                            .map(|value| parse_entity(&value, "harmony voice"))
                            .transpose()?;
                        current_harmony = Some(HarmonyBuilder {
                            entity,
                            voice,
                            ..HarmonyBuilder::default()
                        });
                    }
                    b"kind" => {
                        let harmony = current_harmony
                            .as_mut()
                            .ok_or_else(|| invalid("<kind> occurs outside <harmony>"))?;
                        harmony.triad = attr(&tag, b"triad", reader.decoder())?;
                        harmony.extension = attr(&tag, b"extension", reader.decoder())?;
                    }
                    b"degree" => {
                        let harmony = current_harmony
                            .as_mut()
                            .ok_or_else(|| invalid("<degree> occurs outside <harmony>"))?;
                        harmony.degree = Some(DegreeBuilder {
                            modifier: attr(&tag, b"modifier", reader.decoder())?,
                            ..DegreeBuilder::default()
                        });
                    }
                    _ => {}
                }
                stack.push(name);
                text.clear();
            }
            Event::Text(value) => {
                text.push_str(&value.xml10_content().map_err(|error| xml_error(&error))?);
            }
            Event::CData(value) => {
                text.push_str(&value.decode().map_err(|error| xml_error(&error))?);
            }
            Event::End(tag) => {
                let qualified = tag.name();
                let name = local_name(qualified.as_ref());
                let value = text.trim();
                match name {
                    b"part-name" => {
                        if let Some((part_id, entity)) = score_part.as_ref() {
                            metadata.insert(part_id.clone(), (value.to_owned(), *entity));
                        }
                    }
                    b"score-part" => score_part = None,
                    b"divisions" => {
                        divisions = Some(
                            value
                                .parse::<u32>()
                                .map_err(|error| invalid(format!("invalid divisions: {error}")))?,
                        );
                    }
                    b"offset" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            harmony.onset = value
                                .parse::<i64>()
                                .map_err(|error| invalid(format!("invalid offset: {error}")))?;
                        }
                    }
                    b"root-step" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            harmony.root_step = Some(value.to_owned());
                        }
                    }
                    b"root-alter" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            harmony.root_alter = value
                                .parse::<i8>()
                                .map_err(|error| invalid(format!("invalid root alter: {error}")))?;
                        }
                    }
                    b"bass-step" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            harmony.bass_step = Some(value.to_owned());
                        }
                    }
                    b"bass-alter" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            harmony.bass_alter = value
                                .parse::<i8>()
                                .map_err(|error| invalid(format!("invalid bass alter: {error}")))?;
                        }
                    }
                    b"degree-value" => {
                        if let Some(degree) = current_harmony
                            .as_mut()
                            .and_then(|harmony| harmony.degree.as_mut())
                        {
                            degree.number = Some(value.parse::<u8>().map_err(|error| {
                                invalid(format!("invalid degree value: {error}"))
                            })?);
                        }
                    }
                    b"degree-alter" => {
                        if let Some(degree) = current_harmony
                            .as_mut()
                            .and_then(|harmony| harmony.degree.as_mut())
                        {
                            degree.alteration = value.parse::<i8>().map_err(|error| {
                                invalid(format!("invalid degree alter: {error}"))
                            })?;
                        }
                    }
                    b"degree-type" => {
                        if let Some(degree) = current_harmony
                            .as_mut()
                            .and_then(|harmony| harmony.degree.as_mut())
                        {
                            degree.musicxml_type = Some(value.to_owned());
                        }
                    }
                    b"kind" => {
                        if let Some(harmony) = current_harmony.as_mut()
                            && (harmony.triad.is_none() || harmony.extension.is_none())
                        {
                            let (triad, extension) = standard_kind(value).ok_or_else(|| {
                                invalid(format!(
                                    "MusicXML harmony kind `{value}` is outside the tonal model"
                                ))
                            })?;
                            harmony.triad.get_or_insert_with(|| triad.to_owned());
                            harmony
                                .extension
                                .get_or_insert_with(|| extension.to_owned());
                        }
                    }
                    b"degree" => {
                        if let Some(harmony) = current_harmony.as_mut() {
                            let degree = harmony
                                .degree
                                .take()
                                .ok_or_else(|| invalid("missing degree builder"))?;
                            harmony.degrees.push(degree);
                        }
                    }
                    b"harmony" => {
                        let value = current_harmony
                            .take()
                            .ok_or_else(|| invalid("missing harmony builder"))?;
                        let (_, voice) = current_part
                            .as_ref()
                            .ok_or_else(|| invalid("<harmony> occurs outside <part>"))?;
                        let harmony = build_harmony(value, *voice, harmonies.len(), &mut audit)?;
                        harmonies.push(harmony);
                    }
                    b"part" => current_part = None,
                    _ => {}
                }
                stack.pop();
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if !seen_root {
        return Err(invalid("document lacks <score-partwise>"));
    }
    let projection = StructuralMusicXmlProjection::new(
        divisions.ok_or_else(|| invalid("document lacks <divisions>"))?,
        voices,
        harmonies,
    )?;
    Ok(StructuralMusicXmlImport::new(projection, audit))
}

#[cfg(test)]
mod tests {
    use neume_tonal::{ChordSymbol, TonalSonority};

    use super::*;

    fn id(label: &str) -> EntityId {
        EntityId::from_canonical_slice(label.as_bytes())
    }

    fn chord(symbol: &str) -> TonalChord {
        match ChordSymbol::parse(symbol).unwrap().into_sonority() {
            TonalSonority::Chord(chord) => chord,
            TonalSonority::Polychord(_) => panic!("test requires one chord"),
        }
    }

    #[test]
    fn complex_harmony_and_identity_round_trip_without_notes() {
        let voice = NotationVoice::new(id("voice"), "P1", "Keys").unwrap();
        let harmony = NotationHarmony::new(
            id("harmony"),
            id("voice"),
            960,
            chord("C#maj13(b9,#11,no5,add6)/E#"),
        )
        .unwrap();
        let projection = StructuralMusicXmlProjection::new(480, [voice], [harmony]).unwrap();
        let xml = emit_structural_musicxml(&projection).unwrap();
        let source = String::from_utf8(xml.clone()).unwrap();
        assert!(source.contains("<harmony"));
        assert!(!source.contains("<note"));

        let imported = parse_structural_musicxml(&xml).unwrap();
        assert_eq!(imported.projection(), &projection);
        assert!(imported.audit().notation_limits.is_empty());
        assert!(imported.audit().implementation_losses.is_empty());
    }

    #[test]
    fn missing_ids_are_audited_as_target_limits_not_implementation_loss() {
        let xml = br#"<?xml version="1.0"?>
          <score-partwise version="4.0">
            <part-list><score-part id="P1"><part-name>Keys</part-name></score-part></part-list>
            <part id="P1"><measure number="1"><attributes><divisions>480</divisions></attributes>
              <harmony><offset>0</offset><root><root-step>D</root-step></root>
                <kind neume:triad="minor" neume:extension="minor-seventh">minor-seventh</kind>
              </harmony>
            </measure></part>
          </score-partwise>"#;
        let imported = parse_structural_musicxml(xml).unwrap();
        assert_eq!(imported.projection().harmonies().len(), 1);
        assert_eq!(imported.audit().notation_limits.len(), 2);
        assert!(imported.audit().implementation_losses.is_empty());
    }

    #[test]
    fn standard_musicxml_kind_is_decoded_structurally_without_neume_metadata() {
        let xml = br#"<?xml version="1.0"?>
          <score-partwise version="4.0">
            <part-list><score-part id="P1"><part-name>Keys</part-name></score-part></part-list>
            <part id="P1"><measure number="1"><attributes><divisions>480</divisions></attributes>
              <harmony><offset>0</offset><root><root-step>B</root-step><root-alter>-1</root-alter></root>
                <kind>minor-seventh</kind>
              </harmony>
            </measure></part>
          </score-partwise>"#;
        let imported = parse_structural_musicxml(xml).unwrap();
        assert_eq!(imported.projection().harmonies()[0].chord(), &chord("Bbm7"));
        assert!(imported.audit().implementation_losses.is_empty());
    }
}
