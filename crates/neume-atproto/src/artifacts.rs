//! Explicitly selected attachments for a verified revision.

use std::io::Cursor;

use neume_app::document::DocumentSession;
use neume_bundle::{BundleInspection, BundleLimits, inspect_with_limits};
use neume_dsl::ScheduleError;
use neume_live::runtime::{RuntimeOptions, render_offline, write_stereo_wav};
use neume_live::{ArrangementSection, LivePlugins, TrackKind, from_program_with_scheduler};
use serde_json::{Value, json};
use tempfile::tempdir;

use crate::{
    Error, PROGRAM_MEDIA_TYPE, REVISION, blob, check_imports, digest_hex, invalid, is_sha256,
    program, valid_cid, validate, verify_source,
};

/// Limit for an explicitly selected archive file.
pub const MAX_BUNDLE_BYTES: usize = 16 * 1024 * 1024;
/// Limit for an explicitly selected preview WAV.
pub const MAX_AUDIO_BYTES: usize = 6 * 1024 * 1024;
/// Limit for a separately uploaded typed program document.
pub const MAX_PROGRAM_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
/// Name of the built-in fixed-rate preview renderer.
pub const AUDIO_PROFILE: &str = "neume-stock-offline-stereo-v1";
const BUNDLE_TYPE: &str = "application/octet-stream";
const AUDIO_TYPE: &str = "audio/wav";
const AUDIO_RATE: u32 = 48_000;
const AUDIO_BLOCK_SIZE: u32 = 512;
const AUDIO_CHANNELS: u16 = 2;
const MAX_SECONDS: u32 = 30;
const BUNDLE_MAX_ENTRIES: usize = 1024;

/// One attachment selected independently of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attachment {
    /// A project archive validated by the bundle owner.
    Bundle,
    /// A short rendered WAV bound to the source-only preview profile.
    AudioPreview,
    /// Structured Lexicon JSON for a program too large to place inline.
    ProgramDocument,
}

impl Attachment {
    /// Maximum accepted payload size.
    pub const fn byte_limit(self) -> usize {
        match self {
            Self::Bundle => MAX_BUNDLE_BYTES,
            Self::AudioPreview => MAX_AUDIO_BYTES,
            Self::ProgramDocument => MAX_PROGRAM_DOCUMENT_BYTES,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::AudioPreview => "audioPreview",
            Self::ProgramDocument => "programDocument",
        }
    }

    const fn media_type(self) -> &'static str {
        match self {
            Self::Bundle => BUNDLE_TYPE,
            Self::AudioPreview => AUDIO_TYPE,
            Self::ProgramDocument => PROGRAM_MEDIA_TYPE,
        }
    }
}

/// Produce a draft naming a checked bundle. The archive's exact source must
/// match the revision, and the whole archive is opened under bounded limits.
pub fn attach_bundle(record: &Value, bytes: &[u8], license: &str) -> Result<Value, Error> {
    validate(record)?;
    reject_duplicate(record, Attachment::Bundle)?;
    let checked = inspect_bundle(record, bytes)?;
    let witness = checked.manifest.render_input_witness;
    let mut next = record.clone();
    next["bundle"] = json!({
        "blob": blob(bytes, BUNDLE_TYPE), "sha256": digest_hex(bytes), "license": license,
        "completeInputsSha256": witness.complete_inputs_sha256,
        "projectContentSha256": witness.project_content_sha256,
        "entryCount": checked.manifest.entries.len(),
    });
    include(&mut next, "project-bundle");
    include(&mut next, "project-lock");
    validate(&next)?;
    Ok(next)
}

/// Render a short, built-in preview of the exact revision source.
/// Returns the updated record and its approved bytes together. The optional
/// archive is a separate artifact and does not participate in this render.
pub fn render_preview(
    record: &Value,
    document: &DocumentSession,
    seconds: u32,
    license: &str,
) -> Result<(Value, Vec<u8>), Error> {
    verify_source(record, document.source().as_bytes())?;
    reject_duplicate(record, Attachment::AudioPreview)?;
    if !(1..=MAX_SECONDS).contains(&seconds) {
        return Err(invalid("the WAV preview duration must be 1–30 seconds"));
    }
    let program =
        neume_dsl::parse(document.source()).map_err(|error| Error::Compile(error.to_string()))?;
    check_imports(&program.statements)?;
    let mut session = from_program_with_scheduler(&program, "AT Protocol preview", |program| {
        let schedule = neume_standard::schedule(program)?;
        if !schedule.live_solvers.is_empty() {
            return Err(ScheduleError::StructuralRealization {
                detail: "the offline preview cannot open live solvers".into(),
            });
        }
        Ok(schedule)
    })
    .map_err(|error| Error::Compile(error.to_string()))?;
    if session.tracks.iter().any(|track| match track.kind {
        TrackKind::Midi => !track.output.starts_with("synth:"),
        TrackKind::Audio => true,
        TrackKind::Send | TrackKind::Master => false,
    }) {
        return Err(invalid("the WAV preview uses built-in synths and effects"));
    }
    if session.arrangement.is_empty() && !session.scenes.is_empty() {
        session.arrangement.push(ArrangementSection {
            name: session.scenes[0].name.clone(),
            start_bar: 0,
            end_bar: 1,
            scene_index: 0,
            strategy: String::new(),
            scene_tag: String::new(),
            intensity: None,
            click: None,
        });
    }
    let frames = AUDIO_RATE * seconds;
    let mut plugins = LivePlugins::empty_for(session.tracks.len());

    plugins
        .prepare_for_device(
            session.tracks.len(),
            AUDIO_RATE as f32,
            AUDIO_BLOCK_SIZE as usize,
        )
        .map_err(|error| Error::Compile(error.to_string()))?;
    let samples = render_offline(
        session,
        plugins,
        &RuntimeOptions::default(),
        AUDIO_RATE,
        AUDIO_BLOCK_SIZE,
        u64::from(frames),
    )
    .map_err(|error| Error::Compile(error.to_string()))?;
    let temporary = tempdir()?;
    let staged = temporary.path().join("preview.wav");
    write_stereo_wav(&staged, &samples, AUDIO_RATE)?;
    let bytes = std::fs::read(staged)?;
    validate_wav(&bytes, frames)?;
    let mut next = record.clone();
    next["audioPreview"] = json!({
        "blob": blob(&bytes, AUDIO_TYPE), "sha256": digest_hex(&bytes), "license": license,
        "sourceSha256": record["sourceSha256"], "profile": AUDIO_PROFILE,
        "sampleRate": AUDIO_RATE, "frames": frames, "channels": AUDIO_CHANNELS,
    });
    include(&mut next, "audio");
    include(&mut next, "render-profile");
    validate(&next)?;
    Ok((next, bytes))
}

/// Check an attachment before opening it. Archives go back through the owner
/// validator, and WAVs are decoded within the fixed preview profile limits.
pub fn verify_attachment(record: &Value, asset: Attachment, bytes: &[u8]) -> Result<(), Error> {
    validate(record)?;
    let descriptor = &record[asset.key()];
    if bytes.len() > asset.byte_limit()
        || !descriptor.is_object()
        || descriptor["sha256"] != digest_hex(bytes)
        || descriptor["blob"] != blob(bytes, asset.media_type())
    {
        return Err(invalid("attachment bytes do not match this revision"));
    }
    match asset {
        Attachment::Bundle => {
            let checked = inspect_bundle(record, bytes)?;
            let witness = checked.manifest.render_input_witness;
            if descriptor["completeInputsSha256"] != witness.complete_inputs_sha256
                || descriptor["projectContentSha256"] != witness.project_content_sha256
                || descriptor["entryCount"] != checked.manifest.entries.len()
            {
                return Err(invalid(
                    "the archive witness differs from the selected revision",
                ));
            }
            Ok(())
        }
        Attachment::AudioPreview => {
            let frames = descriptor["frames"]
                .as_u64()
                .expect("validated preview frames") as u32;
            validate_wav(bytes, frames)
        }
        Attachment::ProgramDocument => {
            program::decode_program(&serde_json::from_slice(bytes)?)?;
            Ok(())
        }
    }
}

pub(super) fn validate_descriptors(record: &Value) -> Result<(), Error> {
    for kind in [
        Attachment::Bundle,
        Attachment::AudioPreview,
        Attachment::ProgramDocument,
    ] {
        let Some(descriptor) = record.get(kind.key()) else {
            continue;
        };
        let value = &descriptor["blob"];
        if value["$type"] != "blob"
            || value["mimeType"] != kind.media_type()
            || value["size"]
                .as_u64()
                .is_none_or(|size| size == 0 || size > kind.byte_limit() as u64)
            || !valid_cid(value["ref"]["$link"].as_str(), "bafkrei")
            || !descriptor["sha256"].as_str().is_some_and(is_sha256)
            || descriptor["license"]
                .as_str()
                .is_none_or(|license| license.trim().is_empty())
        {
            return Err(invalid("invalid attachment descriptor"));
        }
        match kind {
            Attachment::Bundle => {
                if !["completeInputsSha256", "projectContentSha256"]
                    .iter()
                    .all(|key| descriptor[key].as_str().is_some_and(is_sha256))
                {
                    return Err(invalid("invalid bundle owner witness"));
                }
            }
            Attachment::AudioPreview => {
                if descriptor["sourceSha256"] != record["sourceSha256"]
                    || descriptor["profile"] != AUDIO_PROFILE
                    || descriptor["sampleRate"] != AUDIO_RATE
                    || descriptor["channels"] != AUDIO_CHANNELS
                    || descriptor["frames"].as_u64().is_none_or(|frames| {
                        !(u64::from(AUDIO_RATE)..=u64::from(AUDIO_RATE * MAX_SECONDS))
                            .contains(&frames)
                    })
                {
                    return Err(invalid("invalid audio preview witness"));
                }
            }
            Attachment::ProgramDocument => {}
        }
    }
    Ok(())
}

fn reject_duplicate(record: &Value, kind: Attachment) -> Result<(), Error> {
    if record["$type"] != REVISION || record.get(kind.key()).is_some() {
        return Err(invalid(
            "expected a revision without an attachment of this kind",
        ));
    }
    Ok(())
}

fn inspect_bundle(record: &Value, bytes: &[u8]) -> Result<BundleInspection, Error> {
    if bytes.len() > MAX_BUNDLE_BYTES {
        return Err(invalid("project bundle exceeds the attachment byte limit"));
    }
    // The path-based owner sees a private copy of the very bytes we hash.
    let temporary = tempdir()?;
    let staged = temporary.path().join("project.neume-bundle");
    std::fs::write(&staged, bytes)?;
    let capped = BundleLimits {
        max_manifest_bytes: 1024 * 1024,
        max_entries: BUNDLE_MAX_ENTRIES,
        max_entry_bytes: MAX_BUNDLE_BYTES as u64,
        max_payload_bytes: MAX_BUNDLE_BYTES as u64,
        max_owner_document_bytes: 4 * 1024 * 1024,
    };
    let checked = inspect_with_limits(&staged, &[], &capped)
        .map_err(|error| Error::Invalid(format!("project bundle: {error}")))?;
    if record["sourceSha256"] != checked.manifest.render_input_witness.source_sha256 {
        return Err(invalid(
            "the checked bundle belongs to a different source revision",
        ));
    }
    Ok(checked)
}

fn validate_wav(bytes: &[u8], frames: u32) -> Result<(), Error> {
    if bytes.len() > MAX_AUDIO_BYTES {
        return Err(invalid("WAV preview exceeds the attachment byte limit"));
    }
    let mut reader = hound::WavReader::new(Cursor::new(bytes))
        .map_err(|error| Error::Invalid(format!("WAV preview: {error}")))?;
    let spec = reader.spec();
    if spec.sample_format != hound::SampleFormat::Int
        || spec.bits_per_sample != 16
        || spec.sample_rate != AUDIO_RATE
        || spec.channels != AUDIO_CHANNELS
        || reader.duration() != frames
    {
        return Err(invalid("the WAV header differs from the preview witness"));
    }
    for sample in reader.samples::<i16>() {
        sample.map_err(|error| Error::Invalid(format!("WAV preview: {error}")))?;
    }
    Ok(())
}

fn include(record: &mut Value, field: &str) {
    if let Some(omissions) = record["omissions"].as_array_mut() {
        omissions.retain(|value| value != field);
    }
}
