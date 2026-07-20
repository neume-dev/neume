//! `neume history` subcommand: inspect a panproto-vcs-backed
//! composition history.
//!
//! Operates on an existing on-disk history (one produced by
//! `neume_history::History::init`). Provides:
//!
//! - `log`: print every revision reachable from HEAD in
//!   reverse-chronological order
//! - `concepts`: print the olog concepts at HEAD or at an
//!   explicit revision, one per line

use std::path::PathBuf;
use std::str::FromStr;

use clap::{Args, Subcommand};
use neume_history::{History, Revision};
use neume_olog::Olog;
use panproto_vcs::ObjectId;

use crate::CliError;

/// Arguments for the `history` subcommand.
#[derive(Args, Debug)]
pub struct HistoryArgs {
    /// Sub-action.
    #[command(subcommand)]
    pub action: HistoryAction,
}

/// Sub-actions of `neume history`.
#[derive(Subcommand, Debug)]
pub enum HistoryAction {
    /// Print every revision reachable from HEAD in
    /// reverse-chronological order.
    Log(HistoryDirArgs),
    /// Print the olog concepts at the given revision (default: HEAD).
    Concepts(HistoryConceptsArgs),
    /// Print the structural diff between two revisions.
    Diff(HistoryDiffArgs),
    /// Print attribution for a schema element walking the commit DAG.
    Blame(HistoryBlameArgs),
    /// Print the lowest common ancestor (merge base) of two
    /// revisions. Empty stdout if the histories are disjoint.
    MergeBase(HistoryMergeBaseArgs),
    /// Exit 0 if `ancestor` is an ancestor of `descendant`,
    /// otherwise exit 1. Useful as a shell-pipeline predicate.
    IsAncestor(HistoryIsAncestorArgs),
    /// Emit the olog at a revision (default HEAD), or the union
    /// olog across every revision when `--union` is set.
    Olog(HistoryOlogArgs),
}

/// Shared "history directory" argument.
#[derive(Args, Debug)]
pub struct HistoryDirArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
}

/// Arguments for `history concepts`.
#[derive(Args, Debug)]
pub struct HistoryConceptsArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// Revision (64-char hex object id). Defaults to HEAD.
    #[arg(long)]
    pub rev: Option<String>,
}

/// Arguments for `history diff`.
#[derive(Args, Debug)]
pub struct HistoryDiffArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// Revision to diff from (64-char hex object id).
    #[arg(long)]
    pub from: String,
    /// Revision to diff to (64-char hex object id).
    #[arg(long)]
    pub to: String,
}

/// Arguments for `history blame`.
#[derive(Args, Debug)]
pub struct HistoryBlameArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// Vertex id (concept name) to blame.
    #[arg(long)]
    pub vertex: String,
    /// Head revision to blame from (defaults to HEAD).
    #[arg(long)]
    pub rev: Option<String>,
}

/// Arguments for `history merge-base`.
#[derive(Args, Debug)]
pub struct HistoryMergeBaseArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// First revision (64-char hex).
    #[arg(long)]
    pub a: String,
    /// Second revision (64-char hex).
    #[arg(long)]
    pub b: String,
}

/// Arguments for `history is-ancestor`.
#[derive(Args, Debug)]
pub struct HistoryIsAncestorArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// Candidate ancestor revision (64-char hex).
    #[arg(long)]
    pub ancestor: String,
    /// Candidate descendant revision (64-char hex).
    #[arg(long)]
    pub descendant: String,
}

/// Arguments for `history olog`.
#[derive(Args, Debug)]
pub struct HistoryOlogArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: PathBuf,
    /// Revision (64-char hex). Ignored when `--union` is set;
    /// defaults to HEAD otherwise.
    #[arg(long)]
    pub rev: Option<String>,
    /// Use the union of every revision's olog rather than a single
    /// revision's olog.
    #[arg(long)]
    pub union: bool,
    /// Output format: `concepts` (one id per line) or `dot`.
    #[arg(long, default_value = "concepts")]
    pub format: HistoryOlogFormat,
}

/// Output format selector for `history olog`.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum HistoryOlogFormat {
    /// One concept id per line, lexicographically sorted.
    Concepts,
    /// Graphviz DOT.
    Dot,
}

/// Dispatch `neume history`.
pub fn run(args: &HistoryArgs) -> Result<(), CliError> {
    match &args.action {
        HistoryAction::Log(a) => run_log(a),
        HistoryAction::Concepts(a) => run_concepts(a),
        HistoryAction::Diff(a) => run_diff(a),
        HistoryAction::Blame(a) => run_blame(a),
        HistoryAction::MergeBase(a) => run_merge_base(a),
        HistoryAction::IsAncestor(a) => run_is_ancestor(a),
        HistoryAction::Olog(a) => run_olog(a),
    }
}

fn run_olog(args: &HistoryOlogArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let olog = if args.union {
        h.olog_of_all_revisions().map_err(history_err)?
    } else {
        let rev = resolve_rev(&h, args.rev.as_deref())?;
        h.olog_at(rev).map_err(history_err)?
    };
    match args.format {
        HistoryOlogFormat::Concepts => {
            let mut names: Vec<String> =
                olog.concepts().map(|v| v.id.as_str().to_owned()).collect();
            names.sort();
            for n in names {
                println!("{n}");
            }
        }
        HistoryOlogFormat::Dot => {
            print!("{}", neume_olog::to_dot(&olog));
        }
    }
    Ok(())
}

fn run_merge_base(args: &HistoryMergeBaseArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let a = parse_rev(&args.a)?;
    let b = parse_rev(&args.b)?;
    if let Some(base) = h.merge_base(a, b).map_err(history_err)? {
        println!("{}", base.object_id());
    }
    Ok(())
}

fn run_is_ancestor(args: &HistoryIsAncestorArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let ancestor = parse_rev(&args.ancestor)?;
    let descendant = parse_rev(&args.descendant)?;
    let ok = h.is_ancestor(ancestor, descendant).map_err(history_err)?;
    if !ok {
        // Predicate false: exit 1 with no output. `main` special-cases
        // `SilentExit` so nothing is printed, keeping this usable in a
        // shell pipeline.
        return Err(CliError::SilentExit(1));
    }
    Ok(())
}

fn run_diff(args: &HistoryDiffArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let from = parse_rev(&args.from)?;
    let to = parse_rev(&args.to)?;
    let d = h.diff(from, to).map_err(history_err)?;
    for v in &d.added_vertices {
        println!("+ vertex {v}");
    }
    for v in &d.removed_vertices {
        println!("- vertex {v}");
    }
    for kc in &d.kind_changes {
        println!(
            "~ vertex {} kind {} -> {}",
            kc.vertex_id, kc.old_kind, kc.new_kind
        );
    }
    for e in &d.added_edges {
        println!(
            "+ edge {} -> {} [{}{}]",
            e.src.as_str(),
            e.tgt.as_str(),
            e.kind.as_str(),
            label_suffix(&e.name)
        );
    }
    for e in &d.removed_edges {
        println!(
            "- edge {} -> {} [{}{}]",
            e.src.as_str(),
            e.tgt.as_str(),
            e.kind.as_str(),
            label_suffix(&e.name)
        );
    }
    for (vid, cd) in &d.modified_constraints {
        for c in &cd.added {
            println!("+ constraint {vid} {}={}", c.sort.as_str(), c.value);
        }
        for c in &cd.removed {
            println!("- constraint {vid} {}={}", c.sort.as_str(), c.value);
        }
        for c in &cd.changed {
            println!(
                "~ constraint {vid} {} {} -> {}",
                c.sort, c.old_value, c.new_value
            );
        }
    }
    Ok(())
}

fn label_suffix(name: &Option<panproto_gat::Name>) -> String {
    match name {
        Some(n) => format!(":{}", n.as_str()),
        None => String::new(),
    }
}

fn parse_rev(hex: &str) -> Result<Revision, CliError> {
    let id = ObjectId::from_str(hex)
        .map_err(|e| CliError::Output(format!("invalid revision `{hex}`: {e}")))?;
    Ok(Revision::from_object_id(id))
}

fn run_blame(args: &HistoryBlameArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let rev = resolve_rev(&h, args.rev.as_deref())?;
    let attr = h.blame_vertex(rev, &args.vertex).map_err(history_err)?;
    println!(
        "{} {} {} {}",
        attr.revision.object_id(),
        attr.author,
        attr.timestamp,
        attr.message
    );
    Ok(())
}

fn run_log(args: &HistoryDirArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let revs = h.revisions().map_err(history_err)?;
    for r in revs {
        let parent_summary = if r.parents.is_empty() {
            "genesis".to_owned()
        } else {
            r.parents
                .iter()
                .map(|p| p.object_id().short())
                .collect::<Vec<_>>()
                .join(",")
        };
        println!(
            "{} {} {} [{}] {}",
            r.revision.object_id(),
            r.author,
            r.timestamp,
            parent_summary,
            r.message
        );
    }
    Ok(())
}

fn run_concepts(args: &HistoryConceptsArgs) -> Result<(), CliError> {
    let h = History::open(&args.dir).map_err(history_err)?;
    let rev = resolve_rev(&h, args.rev.as_deref())?;
    let olog: Olog = h.olog_at(rev).map_err(history_err)?;
    let mut names: Vec<String> = olog.concepts().map(|v| v.id.as_str().to_owned()).collect();
    names.sort();
    for n in names {
        println!("{n}");
    }
    Ok(())
}

fn resolve_rev(h: &History, rev: Option<&str>) -> Result<Revision, CliError> {
    if let Some(hex) = rev {
        let id =
            ObjectId::from_str(hex).map_err(|e| CliError::Output(format!("invalid --rev: {e}")))?;
        return Ok(Revision::from_object_id(id));
    }
    let revs = h.revisions().map_err(history_err)?;
    revs.first()
        .map(|r| r.revision)
        .ok_or_else(|| CliError::Output("history has no revisions".to_owned()))
}

fn history_err(e: neume_history::HistoryError) -> CliError {
    CliError::Output(e.to_string())
}
