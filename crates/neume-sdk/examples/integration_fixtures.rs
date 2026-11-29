//! Export owner-backed evidence and native preview packets for reference scores.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use neume_app::document::{DocumentEdit, DocumentError, DocumentSession};
use neume_control::project_schedule;
use neume_core::MidiEvent;
use neume_dsl::{CoreForm, Expr, PortKind, Program, Schedule, Stmt, elaborate, parse};
use neume_engine::frame_timeline::RenderTimeline;
use neume_engine::render_batch::{
    RENDER_BATCH_HEADER_BYTES, RENDER_EVENT_BYTES, RenderBatch, RenderBatchHeader,
    RenderBatchLimits, RenderEvent, RenderEventKind,
};
use neume_engine::tempo_map::{TempoMap, TempoPoint};
use neume_live::ParamEvaluator;
use neume_realize::OutputReference;
use neume_synth::patch::PatchField;
use neume_synth::{DRUM_CHANNEL, TuningTable};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const RATES: [u32; 2] = [44_100, 48_000];
const SECONDS: u32 = 2;
const MAX_EVENTS: usize = 16;
const MAX_QUEUED: usize = 256;
const AUTOMATION_HZ: u32 = 100;

const SCORES: [(&str, &str, bool); 2] = [
    (
        "cycle-flower",
        "examples/book/cyclic-interlocking/cycle-flower.neu",
        false,
    ),
    (
        "yaman-in-teental",
        "examples/book/hindustani/04-yaman-in-teental.neu",
        true,
    ),
];

#[derive(Clone, Copy)]
enum PreviewPitch<'a> {
    Standard,
    Nearest(&'a TuningTable),
    Tuned(&'a TuningTable),
}

#[derive(Debug)]
struct Track<'a> {
    voice: &'a str,
    bus: &'a str,
    source_channel: u8,
    channel: u8,
    preset: &'a str,
}

struct Control<'a> {
    host: &'a str,
    handle: u16,
    field: PatchField,
    evaluator: ParamEvaluator,
}

fn fixture_files(
    repo: &Path,
    slug: &str,
    source_path: &str,
    approximate: bool,
) -> Result<BTreeMap<String, Vec<u8>>> {
    let source = std::fs::read_to_string(repo.join(source_path))?;
    let mut document = DocumentSession::default();
    document.load(source.as_str(), Some(&source))?;
    let revision = document.request_compile();
    let program = parse(document.source())?;
    let root = neume_standard::standard()?;
    let expanded = elaborate(&program, root.packages()).map_err(|e| format!("{e:?}"))?;
    let traced = root.schedule_traced(&program)?;
    let schedule = &traced.schedule;
    let compiled = document
        .finish_compile(revision, true)
        .ok_or("stale compilation")?;
    let tracks = project_tracks(&program, schedule)?;
    let controls = project_controls(&program, &tracks)?;
    if schedule.tuning.is_some() && !approximate {
        return Err("the exact 12-EDO preview cannot carry the source tuning".into());
    }
    let tuning = schedule
        .tuning
        .as_deref()
        .map(|name| TuningTable::named(name).ok_or_else(|| format!("unknown tuning table {name}")))
        .transpose()?;
    let tempo = tempo_map(schedule)?;

    let mut files = BTreeMap::new();
    let mut previews = Vec::new();
    let pitches = tuning.as_ref().map_or_else(
        || vec![PreviewPitch::Standard],
        |table| vec![PreviewPitch::Nearest(table), PreviewPitch::Tuned(table)],
    );
    for (pitch, sample_rate) in pitches
        .into_iter()
        .flat_map(|pitch| RATES.map(|rate| (pitch, rate)))
    {
        let end_frame = u64::from(sample_rate * SECONDS);
        let mut track_text = format!("{end_frame}\n");
        for track in &tracks {
            writeln!(track_text, "{} {}", track.channel, track.preset)?;
        }
        let (mut events, notes) = project_notes(
            &program,
            schedule,
            &tracks,
            &tempo,
            pitch,
            sample_rate,
            end_frame,
        )?;
        let applies_controls = matches!(pitch, PreviewPitch::Tuned(_));
        if applies_controls {
            prepare_control_events(&controls, sample_rate, &mut events)?;
        }
        events.sort_by_key(|event| (event.frame, event.kind.priority(), event.ordinal));
        if events.len() > MAX_QUEUED {
            return Err("reference preview exceeds the pre-admitted queue capacity".into());
        }
        let packets = pack(&events, tracks.len() as u16, 1, 0, end_frame)?;
        let (suffix, tuning) = match pitch {
            PreviewPitch::Tuned(_) => ("-tuned", schedule.tuning.as_deref()),
            _ => ("", None),
        };
        let packet_name = format!("{slug}-{sample_rate}{suffix}.neub");
        let track_name = format!("{slug}-{sample_rate}{suffix}.tracks");
        previews.push(json!({
            "sample_rate": sample_rate,
            "renderer_tuning": tuning,
            "end_frame_exclusive": end_frame,
            "packet_file": packet_name,
            "packet_sha256": digest(&packets),
            "track_file": track_name,
            "track_sha256": digest(track_text.as_bytes()),
            "notes": notes,
            "control_rate_hz": applies_controls.then_some(AUTOMATION_HZ),
            "ordered_events": events.iter().map(event_receipt).collect::<Vec<_>>(),
        }));
        files.insert(packet_name, packets);
        files.insert(track_name, track_text.into_bytes());
    }

    let (edited_revision, edited) = check_revision_edit(document, schedule.bpm)?;
    let cut = if slug == "cycle-flower" {
        Some(check_revision_cut(
            &program, schedule, &edited, &tracks, &tempo,
        )?)
    } else {
        None
    };
    let registry = root.packages();
    let package_versions: BTreeMap<_, _> = registry
        .packages()
        .map(|package| (package.id.to_string(), package.version.to_string()))
        .collect();
    let package_context = json!({
        "registry": registry.id().as_str(),
        "registry_revision": registry.revision(),
        "packages": package_versions,
        "pattern_transforms": root.transform_registry().names(),
    });
    let handles: Vec<_> = tracks.iter().enumerate().map(|(index, track)| json!({
        "handle": index, "voice": track.voice, "bus": track.bus,
        "source_channel": track.source_channel, "output_channel": track.channel, "preset": track.preset,
    })).collect();
    let profile = json!({
        "id": "neume.preview.prepared-notes.v1",
        "wire_version": 1,
        "sample_clock": "host_absolute_frame",
        "source_time": "tempo map seconds from tick zero rounded to the nearest frame, ties upward",
        "sample_rates": RATES,
        "max_packet_events": MAX_EVENTS,
        "max_queued_events": MAX_QUEUED,
        "seconds": SECONDS,
        "tracks": handles,
        "losses": {
            "window": "Preview is time-limited. Notes sounding at its end release on the final covered frame.",
            "tuning": if approximate { "owner_tuned_or_nearest_12_edo_with_signed_cents_and_source_hz" } else { "12_edo" },
            "automation": "sampled_at_100_hz_for_tuned_audio_or_retained_in_owner_evidence",
            "insert_and_send_effects": "retained_in_owner_evidence_only",
            "clock_and_editing": "control_side_owner_only",
            "roles_and_provenance": "retained_in_owner_evidence_only",
        },
    });
    let graphs: BTreeMap<_, _> = schedule
        .materializations
        .iter()
        .map(|(binding, plan)| {
            (
                binding,
                plan.segments()
                    .iter()
                    .map(|segment| segment.plan().realization().concrete())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let mut manifest = serde_json::to_vec_pretty(&json!({
        "version": 1,
        "score": slug,
        "source_path": source_path,
        "source_sha256": digest(source.as_bytes()),
        "document_revision": compiled.document().get(),
        "package_context_sha256": digest(&serde_json::to_vec(&package_context)?),
        "package_context": package_context,
        "profile_sha256": digest(&serde_json::to_vec(&profile)?),
        "profile": profile,
        "revision_edit": {
            "source_revision": compiled.document().get(),
            "accepted_revision": edited_revision,
            "tempo_bpm": edited.bpm,
            "generation_cut": cut,
        },
        "asset_digests": [],
        "owner": {
            "transport_cycle": schedule.cycle,
            "scale": schedule.scale,
            "root": schedule.root,
            "tuning": schedule.tuning,
            "tuning_table": tuning,
            "bpm": schedule.bpm,
            "ppq": schedule.ppq,
            "tempo": schedule.tempo,
            "elaborated_source": expanded.canonical(),
            "typed_realization_inputs": expanded.definitions.iter().filter_map(|(binding, expr)| match &expr.form {
                CoreForm::Realize { value, seed, .. } => Some(json!({
                    "binding": binding, "seed": seed, "input": value.value,
                })),
                _ => None,
            }).collect::<Vec<_>>(),
            "scheduled_voices": schedule.voices,
            "materializations": project_schedule(schedule),
            "concrete_graphs": graphs,
            "render_trace": traced.trace,
            "parameters": controls.iter().map(|control| json!({
                "host": control.host,
                "handle": control.handle,
                "field_id": control.field.id(),
                "field": control.field.canonical_name(),
                "unit": control.field.plain_unit(),
                "range": control.field.range(),
            })).collect::<Vec<_>>(),
            "control_and_routing_declarations": program.statements.iter().filter(|stmt| matches!(stmt,
                Stmt::ParamMapping { .. } | Stmt::SendDecl { .. } | Stmt::SendRoute { .. } | Stmt::FxDecl { .. }
            )).collect::<Vec<_>>(),
        },
        "previews": previews,
    }))?;
    manifest.push(b'\n');
    files.insert(format!("{slug}.json"), manifest);
    Ok(files)
}

fn tempo_map(schedule: &Schedule) -> Result<TempoMap> {
    Ok(TempoMap::new(
        schedule.ppq,
        schedule
            .tempo
            .iter()
            .map(|point| {
                point.ramp.as_ref().map_or_else(
                    || Ok(TempoPoint::constant(point.at_tick, point.bpm)),
                    |ramp| {
                        Ok::<_, serde_json::Error>(TempoPoint::ramp(
                            point.at_tick,
                            point.bpm,
                            ramp.target_tick,
                            ramp.target_bpm,
                            serde_json::from_value(json!(ramp.curve))?,
                        ))
                    },
                )
            })
            .collect::<std::result::Result<Vec<_>, _>>()?,
    ))
}

fn project_tracks<'a>(program: &'a Program, schedule: &'a Schedule) -> Result<Vec<Track<'a>>> {
    let mut tracks = Vec::new();
    let mut assigned = BTreeSet::new();
    for (voice, pattern) in &schedule.voices {
        let bus = program
            .statements
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::VoiceDecl { name, bus, .. } if name == voice => Some(bus.as_str()),
                _ => None,
            })
            .ok_or_else(|| format!("voice {voice} has no explicit bus"))?;
        let decl = schedule
            .buses
            .get(bus)
            .ok_or_else(|| format!("voice {voice} has no resolved bus"))?;
        if decl.target.kind != PortKind::Synth {
            return Err(format!("voice {voice} requires a non-built-in target").into());
        }
        let preset = decl.target.value.as_str();
        let percussion = decl.channel == Some(DRUM_CHANNEL);
        let source_channels: BTreeSet<_> =
            pattern.events().iter().map(MidiEvent::channel).collect();
        for source_channel in source_channels {
            let channel = if percussion {
                DRUM_CHANNEL
            } else if source_channel != DRUM_CHANNEL && !assigned.contains(&source_channel) {
                source_channel
            } else {
                (0..16)
                    .find(|channel| *channel != DRUM_CHANNEL && !assigned.contains(channel))
                    .ok_or("no unused tonal channel")?
            };
            if !assigned.insert(channel) {
                return Err("multiple percussion targets need independent prepared lanes".into());
            }
            tracks.push(Track {
                voice,
                bus,
                source_channel,
                channel,
                preset,
            });
        }
    }
    if tracks.is_empty() {
        return Err("reference score produced no tracks".into());
    }
    Ok(tracks)
}

fn project_notes(
    program: &Program,
    schedule: &Schedule,
    tracks: &[Track<'_>],
    tempo: &TempoMap,
    pitch: PreviewPitch<'_>,
    sample_rate: u32,
    end_frame: u64,
) -> Result<(Vec<RenderEvent>, Vec<Value>)> {
    let mut events = Vec::new();
    let mut notes = Vec::new();
    let sample = |tick| (tempo.seconds_for_ticks(0, tick) * f64::from(sample_rate)).round() as u64;
    for (handle, track) in tracks.iter().enumerate() {
        let materialization = program.statements.iter().find_map(|stmt| match stmt {
            Stmt::VoiceDecl {
                name,
                body: Expr::Identifier { name: binding, .. },
                ..
            } if name == track.voice => schedule.materializations.get(binding),
            _ => None,
        });
        for (index, note) in schedule.voices[track.voice]
            .events()
            .iter()
            .enumerate()
            .filter(|(_, note)| note.channel() == track.source_channel)
        {
            let start = sample(note.start_tick());
            if start >= end_frame - 1 {
                continue;
            }
            let end = sample(note.start_tick() + note.duration_ticks())
                .max(start + 1)
                .min(end_frame - 1);
            let source_key = note.pitch();
            let mut key = source_key;
            let mut evidence = Value::Null;
            if track.channel != DRUM_CHANNEL
                && let PreviewPitch::Nearest(tuning) | PreviewPitch::Tuned(tuning) = pitch
            {
                let expected = f64::from(tuning.key_to_hz(source_key));
                let error = if matches!(pitch, PreviewPitch::Nearest(_)) {
                    let target = 69.0 + 12.0 * (expected / 440.0).log2();
                    key = target.round().clamp(0.0, 127.0) as u8;
                    let cents = (f64::from(key) - target) * 100.0;
                    if cents.abs() > 50.001 {
                        return Err(format!(
                            "note {source_key} exceeds the 50-cent preview tolerance"
                        )
                        .into());
                    }
                    cents
                } else {
                    0.0
                };
                // Quantize the receipt, not the note decision, for stable fixture hashes.
                evidence = json!({
                    "source_micro_hz": (expected * 1_000_000.0).round() as u64,
                    "output_millicent_error": (error * 1_000.0).round() as i32,
                });
            }
            let mut origins = Vec::new();
            if let Some(materialization) = materialization {
                for segment in materialization.segments() {
                    let plan = segment.plan();
                    for (event_index, owner_note) in plan.pattern().events().iter().enumerate() {
                        let shifted = owner_note
                            .with_start_tick(owner_note.start_tick() + segment.offset_ticks());
                        if shifted != *note {
                            continue;
                        }
                        origins.extend(plan.provenance().iter()
                            .filter(|entry| entry.output() == OutputReference::Event(event_index))
                            .map(|entry| json!({ "plan_id": plan.id(), "output": entry.output(),
                                "concrete_entity": entry.concrete_entity(), "correspondence_id": entry.correspondence_id() })));
                    }
                }
            }
            let ordinal = u32::try_from(notes.len())?;
            let channel = track.channel;
            let handle = u16::try_from(handle)?;
            events.push(RenderEvent {
                frame: start,
                ordinal,
                handle,
                kind: RenderEventKind::NoteOn {
                    channel,
                    key,
                    velocity: note.velocity(),
                },
            });
            events.push(RenderEvent {
                frame: end,
                ordinal,
                handle,
                kind: RenderEventKind::NoteOff { channel, key },
            });
            notes.push(json!({
                "ordinal": ordinal, "voice": track.voice, "source_event_index": index,
                "source_tick": note.start_tick(), "duration_ticks": note.duration_ticks(),
                "source_key": source_key, "output_key": key, "start_frame": start, "end_frame": end,
                "handle": handle, "tuning_projection": evidence, "owner_origins": origins,
            }));
        }
    }
    Ok((events, notes))
}

fn project_controls<'a>(program: &'a Program, tracks: &[Track<'_>]) -> Result<Vec<Control<'a>>> {
    let mut controls = Vec::new();
    for stmt in &program.statements {
        let Stmt::ParamMapping {
            host, param, expr, ..
        } = stmt
        else {
            continue;
        };
        let handle = tracks
            .iter()
            .position(|track| track.voice == host)
            .ok_or_else(|| format!("control scope {host} has no prepared voice"))?;
        let field = PatchField::from_name(param)
            .ok_or_else(|| format!("{host}.{param} has no built-in field mapping"))?;
        if tracks[handle].channel == DRUM_CHANNEL {
            return Err(format!("{host}.{param} requires a drum modifier mapping").into());
        }
        controls.push(Control {
            host,
            handle: u16::try_from(handle)?,
            field,
            evaluator: ParamEvaluator::from_expr(expr, field.range())?,
        });
    }
    Ok(controls)
}

fn prepare_control_events(
    controls: &[Control<'_>],
    sample_rate: u32,
    events: &mut Vec<RenderEvent>,
) -> Result<()> {
    for control in controls {
        let samples = if matches!(control.evaluator, ParamEvaluator::Constant(_)) {
            1
        } else {
            SECONDS * AUTOMATION_HZ
        };
        for point in 0..samples {
            let seconds = f64::from(point) / f64::from(AUTOMATION_HZ);
            let frame = u64::from(point) * u64::from(sample_rate) / u64::from(AUTOMATION_HZ);
            events.push(RenderEvent {
                frame,
                ordinal: u32::try_from(events.len())?,
                handle: control.handle,
                kind: RenderEventKind::Parameter {
                    id: control.field.id(),
                    value: control.evaluator.sample(seconds, control.field.range()),
                },
            });
        }
    }
    Ok(())
}

fn event_receipt(event: &RenderEvent) -> Value {
    let frame = event.frame;
    let ordinal = event.ordinal;
    let handle = event.handle;
    match event.kind {
        RenderEventKind::NoteOn {
            channel,
            key,
            velocity,
        } => json!({
            "frame": frame, "ordinal": ordinal, "handle": handle,
            "operation": "note_on", "channel": channel, "key": key, "velocity": velocity,
        }),
        RenderEventKind::NoteOff { channel, key } => json!({
            "frame": frame, "ordinal": ordinal, "handle": handle,
            "operation": "note_off", "channel": channel, "key": key, "velocity": 0,
        }),
        RenderEventKind::Parameter { id, value } => json!({
            "frame": frame, "ordinal": ordinal, "handle": handle,
            "operation": "parameter", "id": id, "value": value,
        }),
        _ => unreachable!("projection generates notes and built-in parameter values"),
    }
}

fn pack(
    events: &[RenderEvent],
    handles: u16,
    generation: u32,
    mut start: u64,
    end_frame: u64,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut remaining = events;
    let mut sequence = 0;
    loop {
        let (count, end) = if remaining.len() > MAX_EVENTS {
            let boundary = remaining[MAX_EVENTS].frame;
            let count = remaining.partition_point(|event| event.frame < boundary);
            if count == 0 {
                return Err("an equal-frame group exceeds the packet record budget".into());
            }
            (count, boundary)
        } else {
            (remaining.len(), end_frame)
        };
        let mut packet = [0; RENDER_BATCH_HEADER_BYTES + MAX_EVENTS * RENDER_EVENT_BYTES];
        let length = RenderBatch::encode(
            RenderBatchHeader {
                epoch: 1,
                generation,
                sequence,
                start_frame: start,
                end_frame: end,
            },
            &remaining[..count],
            RenderBatchLimits {
                events: MAX_EVENTS as u16,
                handles,
            },
            &mut packet,
        )?;
        bytes.extend_from_slice(&packet[..length]);
        remaining = &remaining[count..];
        if remaining.is_empty() {
            return Ok(bytes);
        }
        start = end;
        sequence += 1;
    }
}

fn check_revision_edit(mut document: DocumentSession, bpm: f64) -> Result<(u64, Schedule)> {
    let initial = document.revision();
    let source = document.source();
    let start = source
        .find("@bpm ")
        .ok_or("reference score lacks explicit tempo")?
        + "@bpm ".len();
    let end = source[start..]
        .find('\n')
        .map_or(source.len(), |length| start + length);
    let edited_bpm = bpm + 1.0;
    let replacement = edited_bpm.to_string();
    let edit = DocumentEdit {
        range: start..end,
        replacement: &replacement,
    };
    let next = document.apply_edits(initial, std::slice::from_ref(&edit))?;
    if !matches!(
        document.apply_edits(initial, &[edit]),
        Err(DocumentError::Stale { .. })
    ) {
        return Err("the source owner accepted a stale edit".into());
    }
    let request = document.request_compile();
    let edited = neume_standard::schedule(&parse(document.source())?)?;
    if (edited.bpm - edited_bpm).abs() > f64::EPSILON
        || request != next
        || document.finish_compile(next, true).is_none()
    {
        return Err("the revised source failed its owner check".into());
    }
    Ok((next.get(), edited))
}

fn check_revision_cut(
    program: &Program,
    active: &Schedule,
    edited: &Schedule,
    tracks: &[Track<'_>],
    active_clock: &TempoMap,
) -> Result<Value> {
    let rate = 48_000;
    let activation = u64::from(rate / 2 + 7);
    let end = u64::from(rate * SECONDS);
    let handles = u16::try_from(tracks.len())?;
    let mut timeline = RenderTimeline::new(1, 1, 0);
    timeline.stage_generation(2, activation, end)?;
    let edited_clock = tempo_map(edited)?;
    let mut next_note_frames = Vec::new();
    for (generation, start, schedule, clock) in [
        (1, 0, active, active_clock),
        (2, activation, edited, &edited_clock),
    ] {
        let (mut events, _) = project_notes(
            program,
            schedule,
            tracks,
            clock,
            PreviewPitch::Standard,
            rate,
            end,
        )?;
        events.retain(|event| event.frame >= start);
        events.sort_by_key(|event| (event.frame, event.kind.priority(), event.ordinal));
        let first = events
            .iter()
            .find(|event| {
                event.frame >= activation && matches!(event.kind, RenderEventKind::NoteOn { .. })
            })
            .ok_or("reference edit must have a note after activation")?;
        next_note_frames.push(first.frame);
        let bytes = pack(&events, handles, generation, start, end)?;
        let mut next = bytes.as_slice();
        while !next.is_empty() {
            let count = usize::from(u16::from_le_bytes(next[20..22].try_into()?));
            let (packet, later) =
                next.split_at(RENDER_BATCH_HEADER_BYTES + count * RENDER_EVENT_BYTES);
            timeline.admit(RenderBatch::decode(
                packet,
                RenderBatchLimits {
                    events: MAX_EVENTS as u16,
                    handles,
                },
            )?)?;
            next = later;
        }
    }
    timeline.arm_generation()?;
    timeline.advance(u32::try_from(activation - 16)?)?;
    let [Some(before), Some(after)] = timeline.advance(32)? else {
        return Err("reference edit did not split the block at activation".into());
    };
    if before.generation != 1
        || after.generation != 2
        || before.end_frame != activation
        || after.start_frame != activation
        || next_note_frames[0] == next_note_frames[1]
    {
        return Err("prepared generation does not reflect the changed owner timing".into());
    }
    Ok(json!({
        "sample_rate": rate,
        "activation_frame": activation,
        "before_generation": before.generation,
        "after_generation": after.generation,
        "next_note_before_edit": next_note_frames[0],
        "next_note_after_edit": next_note_frames[1],
    }))
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let default_output = root.join("examples/integrations/shared/fixtures");
    let argument = std::env::args_os().nth(1);
    let check = argument.as_deref().is_some_and(|arg| arg == "--check");
    let output = if check {
        default_output
    } else {
        argument.map_or(default_output, PathBuf::from)
    };
    if !check {
        std::fs::create_dir_all(&output)?;
    }
    for (slug, path, approximate) in SCORES {
        for (name, bytes) in fixture_files(&root, slug, path, approximate)? {
            let path = output.join(name);
            if check {
                if std::fs::read(&path)? != bytes {
                    return Err(
                        format!("{} differs from the generated evidence", path.display()).into(),
                    );
                }
            } else {
                std::fs::write(path, bytes)?;
            }
        }
    }
    Ok(())
}
