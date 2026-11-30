//! MusicXML 4.0 partwise emitter.
//!
//! Writes a single-part [`Pattern<MidiEvent>`] (or a multi-voice ordered set) as
//! a `score-partwise` MusicXML 4.0 document. Every byte is emitted
//! through `quick_xml::Writer` operating on a typed
//! `quick_xml::events::Event` stream: the AST-emission pipeline
//! specialised to XML. No `format!`-as-source, no string
//! concatenation against the output buffer.
//!
//! The output covers the
//! subset every notation editor (MuseScore, Dorico, Sibelius, Finale)
//! understands: `<note>` / `<rest>` / `<duration>` / `<voice>` /
//! `<chord>`, plus a single `<measure>` per bar and a `<divisions>`
//! value derived from the source PPQ.
//!
//! This is intentionally minimal: the goal is round-trippable event
//! data, not full notation. Slurs, dynamics, articulations, and
//! key/time-signature changes are not emitted.

use std::io::Cursor;
use std::path::Path;

use neume_core::Pattern;
use neume_core::event::MidiEvent;
use neume_core::ticks::{BAR, Meter, Ticks};
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event as XmlEvent};

use crate::report::TargetDiagnosticDescriptor;

/// Export-report diagnostics owned by the MusicXML writer.
pub const MUSICXML_REPORT_DIAGNOSTICS: &[TargetDiagnosticDescriptor] = &[
    TargetDiagnosticDescriptor::new(
        "neume_output::musicxml",
        "musicxml.performance_data_not_emitted",
        "MusicXML output does not encode velocity, MIDI channel, tempo, or automation",
    ),
    TargetDiagnosticDescriptor::new(
        "neume_output::musicxml",
        "musicxml.notation_detail_not_emitted",
        "MusicXML output does not encode dynamics, articulations, slurs, or signature changes",
    ),
];

const PITCH_STEPS: [&str; 12] = ["C", "C", "D", "D", "E", "F", "F", "G", "G", "A", "A", "B"];
const PITCH_ALTERS: [i32; 12] = [0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0];

fn midi_to_pitch_xml(midi: u8) -> (&'static str, i32, i32) {
    let pc = (midi % 12) as usize;
    let octave = i32::from(midi) / 12 - 1;
    (PITCH_STEPS[pc], PITCH_ALTERS[pc], octave)
}

fn ticks_to_xml_duration(ticks: Ticks, divisions: u32, ppq: u32) -> u32 {
    let raw = (ticks as f64) * f64::from(divisions) / f64::from(ppq);
    raw.round().max(1.0) as u32
}

/// Settings for [`write_musicxml`] and [`write_multi_voice_musicxml`].
#[derive(Clone, Debug)]
pub struct MusicXmlOptions<'a> {
    /// Display name written into `<part-name>` for the single-part form.
    pub part_name: &'a str,
    /// XML id used for the `<part>`.
    pub part_id: &'a str,
    /// `<divisions>` value (subdivisions per quarter).
    pub divisions: u32,
    /// Source pattern PPQ.
    pub ppq: u32,
    /// Tick length of one bar.
    pub bar_ticks: Ticks,
    /// Time signature emitted as `<time><beats>` / `<beat-type>`.
    pub meter: Meter,
    /// Optional `<work-title>` value.
    pub work_title: &'a str,
}

impl Default for MusicXmlOptions<'_> {
    fn default() -> Self {
        Self {
            part_name: "neume",
            part_id: "P1",
            divisions: 480,
            ppq: 480,
            bar_ticks: BAR,
            meter: Meter::standard(),
            work_title: "",
        }
    }
}

fn write_text<W: std::io::Write>(
    w: &mut Writer<W>,
    tag: &str,
    text: &str,
) -> quick_xml::Result<()> {
    w.write_event(XmlEvent::Start(BytesStart::new(tag)))?;
    w.write_event(XmlEvent::Text(BytesText::new(text)))?;
    w.write_event(XmlEvent::End(BytesEnd::new(tag)))?;
    Ok(())
}

/// Emit the optional `<work>` and `<identification>` header blocks.
/// The `<work-title>` element appears only when `work_title` is
/// non-empty; the `<identification><creator type="composer">` element
/// appears only when `composer` is non-empty.
fn write_header_meta<W: std::io::Write>(
    w: &mut Writer<W>,
    work_title: &str,
    composer: &str,
) -> quick_xml::Result<()> {
    if !work_title.is_empty() {
        w.write_event(XmlEvent::Start(BytesStart::new("work")))?;
        write_text(w, "work-title", work_title)?;
        w.write_event(XmlEvent::End(BytesEnd::new("work")))?;
    }
    if !composer.is_empty() {
        w.write_event(XmlEvent::Start(BytesStart::new("identification")))?;
        let mut creator = BytesStart::new("creator");
        creator.push_attribute(("type", "composer"));
        w.write_event(XmlEvent::Start(creator))?;
        w.write_event(XmlEvent::Text(BytesText::new(composer)))?;
        w.write_event(XmlEvent::End(BytesEnd::new("creator")))?;
        w.write_event(XmlEvent::End(BytesEnd::new("identification")))?;
    }
    Ok(())
}

fn write_attributes_block<W: std::io::Write>(
    w: &mut Writer<W>,
    divisions: u32,
    meter: Meter,
) -> quick_xml::Result<()> {
    w.write_event(XmlEvent::Start(BytesStart::new("attributes")))?;
    write_text(w, "divisions", &divisions.to_string())?;
    w.write_event(XmlEvent::Start(BytesStart::new("key")))?;
    write_text(w, "fifths", "0")?;
    w.write_event(XmlEvent::End(BytesEnd::new("key")))?;
    w.write_event(XmlEvent::Start(BytesStart::new("time")))?;
    write_text(w, "beats", &meter.beats_per_bar.to_string())?;
    write_text(w, "beat-type", &meter.beat_unit.to_string())?;
    w.write_event(XmlEvent::End(BytesEnd::new("time")))?;
    w.write_event(XmlEvent::Start(BytesStart::new("clef")))?;
    write_text(w, "sign", "G")?;
    write_text(w, "line", "2")?;
    w.write_event(XmlEvent::End(BytesEnd::new("clef")))?;
    w.write_event(XmlEvent::End(BytesEnd::new("attributes")))?;
    Ok(())
}

fn write_note<W: std::io::Write>(
    w: &mut Writer<W>,
    ev: &MidiEvent,
    divisions: u32,
    ppq: u32,
    is_chord: bool,
) -> quick_xml::Result<()> {
    let (step, alter, octave) = midi_to_pitch_xml(ev.pitch());
    w.write_event(XmlEvent::Start(BytesStart::new("note")))?;
    if is_chord {
        w.write_event(XmlEvent::Empty(BytesStart::new("chord")))?;
    }
    w.write_event(XmlEvent::Start(BytesStart::new("pitch")))?;
    write_text(w, "step", step)?;
    if alter != 0 {
        write_text(w, "alter", &alter.to_string())?;
    }
    write_text(w, "octave", &octave.to_string())?;
    w.write_event(XmlEvent::End(BytesEnd::new("pitch")))?;
    write_text(
        w,
        "duration",
        &ticks_to_xml_duration(ev.duration_ticks(), divisions, ppq).to_string(),
    )?;
    write_text(w, "voice", "1")?;
    w.write_event(XmlEvent::End(BytesEnd::new("note")))?;
    Ok(())
}

fn write_rest<W: std::io::Write>(
    w: &mut Writer<W>,
    ticks: Ticks,
    divisions: u32,
    ppq: u32,
) -> quick_xml::Result<()> {
    w.write_event(XmlEvent::Start(BytesStart::new("note")))?;
    w.write_event(XmlEvent::Empty(BytesStart::new("rest")))?;
    write_text(
        w,
        "duration",
        &ticks_to_xml_duration(ticks, divisions, ppq).to_string(),
    )?;
    write_text(w, "voice", "1")?;
    w.write_event(XmlEvent::End(BytesEnd::new("note")))?;
    Ok(())
}

fn ceil_div(a: Ticks, b: Ticks) -> i64 {
    if b == 0 { 1 } else { (a + b - 1).div_euclid(b) }
}

fn pattern_end(pattern: &Pattern<MidiEvent>, bar_ticks: Ticks) -> Ticks {
    pattern
        .events()
        .iter()
        .map(|e| e.start_tick() + e.duration_ticks())
        .max()
        .unwrap_or(bar_ticks)
}

fn bucket_by_bar(
    pattern: &Pattern<MidiEvent>,
    bar_ticks: Ticks,
    bar_count: usize,
) -> Vec<Vec<&MidiEvent>> {
    let mut buckets: Vec<Vec<&MidiEvent>> = (0..bar_count).map(|_| Vec::new()).collect();
    for ev in pattern.events() {
        let mut idx = ev.start_tick().div_euclid(bar_ticks) as usize;
        if idx >= bar_count {
            idx = bar_count - 1;
        }
        buckets[idx].push(ev);
    }
    for bucket in &mut buckets {
        bucket.sort_by_key(|e| e.start_tick());
    }
    buckets
}

fn write_part<W: std::io::Write>(
    w: &mut Writer<W>,
    part_id: &str,
    pattern: &Pattern<MidiEvent>,
    bar_count: usize,
    opts: &MusicXmlOptions<'_>,
) -> quick_xml::Result<()> {
    let mut part_start = BytesStart::new("part");
    part_start.push_attribute(("id", part_id));
    w.write_event(XmlEvent::Start(part_start))?;

    let buckets = bucket_by_bar(pattern, opts.bar_ticks, bar_count);
    for (b, bucket) in buckets.into_iter().enumerate() {
        let mut measure_start = BytesStart::new("measure");
        let measure_no = (b + 1).to_string();
        measure_start.push_attribute(("number", measure_no.as_str()));
        w.write_event(XmlEvent::Start(measure_start))?;
        if b == 0 {
            write_attributes_block(w, opts.divisions, opts.meter)?;
        }
        let mut cursor: Ticks = (b as i64) * opts.bar_ticks;
        let mut i = 0;
        while i < bucket.len() {
            let group_start = bucket[i].start_tick();
            let mut j = i;
            while j < bucket.len() && bucket[j].start_tick() == group_start {
                j += 1;
            }
            if group_start > cursor {
                write_rest(w, group_start - cursor, opts.divisions, opts.ppq)?;
            }
            let group_duration = bucket[i].duration_ticks();
            for (k, ev) in bucket[i..j].iter().enumerate() {
                write_note(w, ev, opts.divisions, opts.ppq, k > 0)?;
            }
            cursor = group_start + group_duration;
            i = j;
        }
        let bar_end = ((b + 1) as i64) * opts.bar_ticks;
        if cursor < bar_end {
            write_rest(w, bar_end - cursor, opts.divisions, opts.ppq)?;
        }
        w.write_event(XmlEvent::End(BytesEnd::new("measure")))?;
    }

    w.write_event(XmlEvent::End(BytesEnd::new("part")))?;
    Ok(())
}

/// Write `pattern` as a single-part MusicXML 4.0 document.
///
/// This emits no `<creator>` credit; call
/// [`write_musicxml_with_composer`] to add a `<identification>` block.
pub fn write_musicxml(
    pattern: &Pattern<MidiEvent>,
    path: impl AsRef<Path>,
    opts: &MusicXmlOptions<'_>,
) -> Result<(), MusicXmlError> {
    write_musicxml_with_composer(pattern, path, opts, "")
}

/// Write `pattern` as a single-part MusicXML 4.0 document, adding a
/// `<identification><creator type="composer">` block when `composer`
/// is non-empty. The `<work-title>` comes from `opts.work_title` as in
/// [`write_musicxml`].
pub fn write_musicxml_with_composer(
    pattern: &Pattern<MidiEvent>,
    path: impl AsRef<Path>,
    opts: &MusicXmlOptions<'_>,
    composer: &str,
) -> Result<(), MusicXmlError> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut w = Writer::new_with_indent(Cursor::new(&mut buf), b' ', 2);
        w.write_event(XmlEvent::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

        let mut score = BytesStart::new("score-partwise");
        score.push_attribute(("version", "4.0"));
        w.write_event(XmlEvent::Start(score))?;

        write_header_meta(&mut w, opts.work_title, composer)?;

        w.write_event(XmlEvent::Start(BytesStart::new("part-list")))?;
        let mut score_part = BytesStart::new("score-part");
        score_part.push_attribute(("id", opts.part_id));
        w.write_event(XmlEvent::Start(score_part))?;
        write_text(&mut w, "part-name", opts.part_name)?;
        w.write_event(XmlEvent::End(BytesEnd::new("score-part")))?;
        w.write_event(XmlEvent::End(BytesEnd::new("part-list")))?;

        let end = pattern_end(pattern, opts.bar_ticks);
        let bar_count = ceil_div(end, opts.bar_ticks).max(1) as usize;
        write_part(&mut w, opts.part_id, pattern, bar_count, opts)?;

        w.write_event(XmlEvent::End(BytesEnd::new("score-partwise")))?;
    }
    std::fs::write(path_ref, buf)?;
    Ok(())
}

/// Write `voices` as a single MusicXML score-partwise document; each
/// `(name, pattern)` becomes one `<part>` whose display name is
/// `name`. The bar count is the maximum across all voices.
pub fn write_multi_voice_musicxml(
    voices: &[(&str, &Pattern<MidiEvent>)],
    path: impl AsRef<Path>,
    opts: &MusicXmlOptions<'_>,
) -> Result<(), MusicXmlError> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let buf = encode_multi_voice_musicxml(voices, opts)?;
    std::fs::write(path_ref, buf)?;
    Ok(())
}

/// Encode `voices` as one deterministic MusicXML score in memory.
///
/// This is the byte-producing owner used by the path writer and by semantic
/// translation routes that must not duplicate XML framing.
pub fn encode_multi_voice_musicxml(
    voices: &[(&str, &Pattern<MidiEvent>)],
    opts: &MusicXmlOptions<'_>,
) -> Result<Vec<u8>, MusicXmlError> {
    encode_multi_voice_musicxml_with_extent(voices, opts, None)
}

/// Encode a deterministic MusicXML score with an explicit minimum extent.
///
/// `min_end_tick` is materialized as trailing rests, preserving silent score
/// duration without changing the file writer's established options type.
pub fn encode_multi_voice_musicxml_with_extent(
    voices: &[(&str, &Pattern<MidiEvent>)],
    opts: &MusicXmlOptions<'_>,
    min_end_tick: Option<Ticks>,
) -> Result<Vec<u8>, MusicXmlError> {
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut w = Writer::new_with_indent(Cursor::new(&mut buf), b' ', 2);
        w.write_event(XmlEvent::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

        let mut score = BytesStart::new("score-partwise");
        score.push_attribute(("version", "4.0"));
        w.write_event(XmlEvent::Start(score))?;

        write_header_meta(&mut w, opts.work_title, "")?;

        w.write_event(XmlEvent::Start(BytesStart::new("part-list")))?;
        for (i, (name, _)) in voices.iter().enumerate() {
            let id = format!("P{}", i + 1);
            let mut score_part = BytesStart::new("score-part");
            score_part.push_attribute(("id", id.as_str()));
            w.write_event(XmlEvent::Start(score_part))?;
            write_text(&mut w, "part-name", name)?;
            w.write_event(XmlEvent::End(BytesEnd::new("score-part")))?;
        }
        w.write_event(XmlEvent::End(BytesEnd::new("part-list")))?;

        let overall_end = voices
            .iter()
            .map(|(_, p)| pattern_end(p, opts.bar_ticks))
            .max()
            .unwrap_or(opts.bar_ticks)
            .max(min_end_tick.unwrap_or(0));
        let bar_count = ceil_div(overall_end, opts.bar_ticks).max(1) as usize;

        for (i, (_name, pat)) in voices.iter().enumerate() {
            let id = format!("P{}", i + 1);
            write_part(&mut w, &id, pat, bar_count, opts)?;
        }

        w.write_event(XmlEvent::End(BytesEnd::new("score-partwise")))?;
    }
    Ok(buf)
}

/// Errors from the MusicXML writer.
#[derive(Debug, thiserror::Error)]
pub enum MusicXmlError {
    /// XML emission failure from `quick_xml`.
    #[error("XML emission error: {0}")]
    Xml(#[from] quick_xml::Error),
    /// I/O error while creating directories or writing the file.
    #[error("MusicXML write I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_step_alter_octave_for_middle_c() {
        let (step, alter, octave) = midi_to_pitch_xml(60);
        assert_eq!(step, "C");
        assert_eq!(alter, 0);
        assert_eq!(octave, 4);
    }

    #[test]
    fn in_memory_multi_voice_encoder_matches_path_writer() {
        let pattern = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "voice");
        let voices = [("voice", &pattern)];
        let options = MusicXmlOptions::default();
        let encoded = encode_multi_voice_musicxml(&voices, &options).unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        write_multi_voice_musicxml(&voices, file.path(), &options).unwrap();
        assert_eq!(encoded, std::fs::read(file.path()).unwrap());
    }

    #[test]
    fn writes_score_partwise_with_one_measure_per_bar() {
        let p = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * 480, 240, 60 + i as u8, 100, 0).unwrap()),
            "p",
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.musicxml");
        write_musicxml(&p, &path, &MusicXmlOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("<score-partwise"));
        assert!(body.contains("<part-list>"));
        assert_eq!(body.matches("<measure").count(), 1);
    }

    #[test]
    fn chord_group_single_cursor_advance() {
        use quick_xml::Reader;
        use quick_xml::events::Event as RxEvent;

        // Two notes sharing start_tick 0 form one chord group; a third
        // note starts a quarter later. The chord advances the cursor
        // only once, so the measure's non-chord (cursor-advancing)
        // durations sum to exactly one bar.
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 480, 60, 100, 0).unwrap(),
                MidiEvent::new(0, 480, 64, 100, 0).unwrap(),
                MidiEvent::new(480, 480, 67, 100, 0).unwrap(),
            ],
            "chord",
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chord.musicxml");
        write_musicxml(&p, &path, &MusicXmlOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();

        // Exactly one bar is emitted and it carries a <chord/> element.
        assert_eq!(body.matches("<measure").count(), 1);
        assert_eq!(body.matches("<chord/>").count(), 1);

        // Parse the measure and sum the durations of every note that is
        // not a <chord/> member (rests included); these advance the
        // cursor and must fill exactly one bar of divisions.
        let mut reader = Reader::from_str(&body);
        let mut total: i64 = 0;
        let mut in_note = false;
        let mut is_chord = false;
        let mut in_duration = false;
        let mut note_dur: i64 = 0;
        loop {
            match reader.read_event().unwrap() {
                RxEvent::Start(e) if e.name().as_ref() == b"note" => {
                    in_note = true;
                    is_chord = false;
                    note_dur = 0;
                }
                RxEvent::Empty(e) if e.name().as_ref() == b"chord" => {
                    is_chord = true;
                }
                RxEvent::Start(e) if e.name().as_ref() == b"duration" => {
                    in_duration = true;
                }
                RxEvent::Text(t) if in_duration => {
                    note_dur = std::str::from_utf8(t.as_ref())
                        .unwrap()
                        .trim()
                        .parse()
                        .unwrap();
                }
                RxEvent::End(e) if e.name().as_ref() == b"duration" => {
                    in_duration = false;
                }
                RxEvent::End(e) if e.name().as_ref() == b"note" => {
                    if in_note && !is_chord {
                        total += note_dur;
                    }
                    in_note = false;
                }
                RxEvent::Eof => break,
                _ => {}
            }
        }
        // divisions == ppq == 480, so one tick equals one division; a
        // bar of BAR ticks is BAR divisions.
        assert_eq!(total, BAR);
    }

    #[test]
    fn default_meter_emits_four_four_time() {
        let p = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("common.musicxml");
        write_musicxml(&p, &path, &MusicXmlOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("<time>"));
        assert!(body.contains("<beats>4</beats>"));
        assert!(body.contains("<beat-type>4</beat-type>"));
    }

    #[test]
    fn six_eight_meter_emits_matching_time_signature() {
        let bar = Meter::new(6, 8).ticks_per_bar();
        let p = Pattern::from_events([MidiEvent::new(0, bar, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("compound.musicxml");
        let opts = MusicXmlOptions {
            bar_ticks: bar,
            meter: Meter::new(6, 8),
            ..MusicXmlOptions::default()
        };
        write_musicxml(&p, &path, &opts).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("<time>"));
        assert!(body.contains("<beats>6</beats>"));
        assert!(body.contains("<beat-type>8</beat-type>"));
        // Exactly one measure holds a 6/8 bar.
        assert_eq!(body.matches("<measure").count(), 1);
    }

    #[test]
    fn composer_emits_identification_creator() {
        let p = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("titled.musicxml");
        let opts = MusicXmlOptions {
            work_title: "Quartet in C",
            ..MusicXmlOptions::default()
        };
        write_musicxml_with_composer(&p, &path, &opts, "J. S. Bach").unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("<work-title>Quartet in C</work-title>"));
        assert!(body.contains("<identification>"));
        assert!(body.contains(r#"<creator type="composer">J. S. Bach</creator>"#));
    }

    #[test]
    fn no_composer_omits_identification() {
        let p = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.musicxml");
        write_musicxml(&p, &path, &MusicXmlOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(!body.contains("<identification>"));
    }

    #[test]
    fn multi_voice_emits_one_part_per_voice() {
        let a = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "a");
        let b = Pattern::from_events([MidiEvent::new(0, 240, 64, 100, 0).unwrap()], "b");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi.musicxml");
        write_multi_voice_musicxml(
            &[("alpha", &a), ("beta", &b)],
            &path,
            &MusicXmlOptions::default(),
        )
        .unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert_eq!(body.matches("<part id=").count(), 2);
        assert!(body.contains("alpha"));
        assert!(body.contains("beta"));
    }
}
