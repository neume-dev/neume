//! Command-line entry point for offline AT Protocol score operations.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use neume_app::document::{DocumentSession, MAX_SOURCE_BYTES};
use neume_atproto::artifacts::{Attachment, attach_bundle, render_preview, verify_attachment};
use neume_atproto::{MAX_RECORD_BYTES, RevisionMetadata, check_identity, preview, verify_source};

#[derive(Parser)]
#[command(about = "Preview and verify an AT Protocol score revision locally")]
struct Arguments {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Print the exact source-only publication draft as JSON.
    Preview {
        /// Self-contained .neu source selected for this draft.
        source: PathBuf,
        /// DID-based AT URI of the destination composition.
        #[arg(long)]
        composition: String,
        /// Publication time in AT Protocol datetime form.
        #[arg(long)]
        created_at: String,
        /// License of the source you selected.
        #[arg(long)]
        license: String,
        /// JSON file with the exact parent revision URI and CID.
        #[arg(long)]
        parent: Option<PathBuf>,
        /// JSON file with the remixed revision URI and CID.
        #[arg(long)]
        remix_of: Option<PathBuf>,
    },
    /// Add a selected checked project bundle to a revision draft.
    AttachBundle {
        record: PathBuf,
        bundle: PathBuf,
        #[arg(long)]
        license: String,
    },
    /// Render a short WAV from the exact revision source and add it to the draft.
    RenderPreview {
        record: PathBuf,
        source: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value_t = 4)]
        seconds: u32,
        #[arg(long)]
        license: String,
    },
    /// Recheck a downloaded archive or WAV against a verified revision.
    VerifyAttachment {
        record: PathBuf,
        file: PathBuf,
        #[arg(long, value_enum)]
        kind: AttachmentKind,
    },
    /// Verify that the saved source comes from this revision.
    Verify { record: PathBuf, source: PathBuf },
    /// Check the pinned Panproto identity migration of a record.
    CheckIdentity { record: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
enum AttachmentKind {
    Bundle,
    AudioPreview,
}

fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "input exceeds the byte limit",
        ));
    }
    Ok(bytes)
}

fn read_record(path: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&read(path, MAX_RECORD_BYTES)?)?)
}

fn read_source(path: &Path) -> Result<DocumentSession, Box<dyn std::error::Error>> {
    let mut document = DocumentSession::default();
    document.load(String::from_utf8(read(path, MAX_SOURCE_BYTES)?)?, None)?;
    Ok(document)
}

fn print_record(record: &serde_json::Value) -> Result<(), Box<dyn std::error::Error>> {
    serde_json::to_writer_pretty(io::stdout().lock(), record)?;
    println!();
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.as_file_mut().flush()?;
    temporary.persist_noclobber(path)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match Arguments::parse().action {
        Action::Preview {
            source,
            composition,
            created_at,
            license,
            parent,
            remix_of,
        } => {
            let parent = parent.as_deref().map(read_record).transpose()?;
            let remix_of = remix_of.as_deref().map(read_record).transpose()?;
            let document = read_source(&source)?;
            let record = preview(
                &document,
                &RevisionMetadata {
                    composition: &composition,
                    created_at: &created_at,
                    license: &license,
                    parent: parent.as_ref(),
                    remix_of: remix_of.as_ref(),
                },
            )?;
            print_record(&record)?;
        }
        Action::AttachBundle {
            record,
            bundle,
            license,
        } => {
            let bytes = read(&bundle, Attachment::Bundle.byte_limit())?;
            let updated = attach_bundle(&read_record(&record)?, &bytes, &license)?;
            print_record(&updated)?;
        }
        Action::RenderPreview {
            record,
            source,
            output,
            seconds,
            license,
        } => {
            let (updated, wav) = render_preview(
                &read_record(&record)?,
                &read_source(&source)?,
                seconds,
                &license,
            )?;
            write_new(&output, &wav)?;
            print_record(&updated)?;
        }
        Action::VerifyAttachment { record, file, kind } => {
            let kind = match kind {
                AttachmentKind::Bundle => Attachment::Bundle,
                AttachmentKind::AudioPreview => Attachment::AudioPreview,
            };
            verify_attachment(
                &read_record(&record)?,
                kind,
                &read(&file, kind.byte_limit())?,
            )?;
            println!("Verified the selected attachment.");
        }
        Action::Verify { record, source } => {
            verify_source(&read_record(&record)?, &read(&source, MAX_SOURCE_BYTES)?)?;
            println!("Verified the exact revision source.");
        }
        Action::CheckIdentity { record } => {
            check_identity(&read_record(&record)?)?;
            println!("Panproto preserved the declared record fields.");
        }
    }
    Ok(())
}
