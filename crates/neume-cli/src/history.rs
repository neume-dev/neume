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
//! - `branch`, `merge`, `blame-bar`, and `bisect`: operate on the
//!   program-shaped session history facade

use std::path::{Path, PathBuf};
use std::str::FromStr;

use clap::{Args, Subcommand};
use neume_history::session::SessionHistory;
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
    #[command(
        after_help = "EXAMPLES:\n  neume history log\n  neume history log --dir .neume-history"
    )]
    Log(HistoryDirArgs),
    /// Print the olog concepts at the given revision (default: HEAD).
    #[command(
        after_help = "EXAMPLES:\n  neume history concepts\n  neume history concepts --rev REVISION"
    )]
    Concepts(HistoryConceptsArgs),
    /// Print the structural diff between two revisions.
    #[command(after_help = "EXAMPLES:\n  neume history diff --from REV1 --to REV2")]
    Diff(HistoryDiffArgs),
    /// Print attribution for a schema element walking the commit DAG.
    #[command(after_help = "EXAMPLES:\n  neume history blame --vertex voice.lead")]
    Blame(HistoryBlameArgs),
    /// Print the lowest common ancestor (merge base) of two
    /// revisions. Empty stdout if the histories are disjoint.
    #[command(after_help = "EXAMPLES:\n  neume history merge-base --a REV1 --b REV2")]
    MergeBase(HistoryMergeBaseArgs),
    /// Exit 0 if `ancestor` is an ancestor of `descendant`,
    /// otherwise exit 1. Useful as a shell-pipeline predicate.
    #[command(
        after_help = "EXAMPLES:\n  neume history is-ancestor --ancestor REV1 --descendant REV2"
    )]
    IsAncestor(HistoryIsAncestorArgs),
    /// Emit the olog at a revision (default HEAD), or the union
    /// olog across every revision when `--union` is set.
    #[command(
        after_help = "EXAMPLES:\n  neume history olog --rev REVISION\n  neume history olog --union --format dot"
    )]
    Olog(HistoryOlogArgs),
    /// Create a named branch at a revision.
    #[command(after_help = "EXAMPLES:\n  neume history branch --name experiment --at REVISION")]
    Branch(HistoryBranchArgs),
    /// Merge a named branch into the current branch.
    #[command(after_help = "EXAMPLES:\n  neume history merge --branch experiment")]
    Merge(HistoryMergeArgs),
    /// Blame the statement that introduced a covered bar.
    #[command(after_help = "EXAMPLES:\n  neume history blame-bar --bar 8")]
    BlameBar(HistoryBlameBarArgs),
    /// Find the first revision introducing a schema vertex.
    #[command(
        after_help = "EXAMPLES:\n  neume history bisect --good REV1 --bad REV2 --vertex voice.lead"
    )]
    Bisect(HistoryBisectArgs),
}

/// Shared "history directory" argument.
#[derive(Args, Debug)]
pub struct HistoryDirArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
}

/// Arguments for `history concepts`.
#[derive(Args, Debug)]
pub struct HistoryConceptsArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// Revision (64-char hex object id). Defaults to HEAD.
    #[arg(long)]
    pub rev: Option<String>,
}

/// Arguments for `history diff`.
#[derive(Args, Debug)]
pub struct HistoryDiffArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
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
    pub dir: Option<PathBuf>,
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
    pub dir: Option<PathBuf>,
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
    pub dir: Option<PathBuf>,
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
    pub dir: Option<PathBuf>,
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

/// Arguments for `history branch`.
#[derive(Args, Debug)]
pub struct HistoryBranchArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// Branch name.
    #[arg(long)]
    pub name: String,
    /// Revision at which the branch starts.
    #[arg(long)]
    pub at: String,
}

/// Arguments for `history merge`.
#[derive(Args, Debug)]
pub struct HistoryMergeArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// Branch to merge into the current branch.
    #[arg(long)]
    pub branch: String,
    /// Commit author.
    #[arg(long, default_value = "neume-cli")]
    pub author: String,
}

/// Arguments for `history blame-bar`.
#[derive(Args, Debug)]
pub struct HistoryBlameBarArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// One-based bar number to attribute.
    #[arg(long)]
    pub bar: u32,
}

/// Arguments for `history bisect`.
#[derive(Args, Debug)]
pub struct HistoryBisectArgs {
    /// Path to a panproto-vcs-backed history directory.
    #[arg(long)]
    pub dir: Option<PathBuf>,
    /// Known-good revision.
    #[arg(long)]
    pub good: String,
    /// Known-bad revision.
    #[arg(long)]
    pub bad: String,
    /// Schema vertex whose introduction defines the regression.
    #[arg(long)]
    pub vertex: String,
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
        HistoryAction::Branch(a) => run_branch(a),
        HistoryAction::Merge(a) => run_merge(a),
        HistoryAction::BlameBar(a) => run_blame_bar(a),
        HistoryAction::Bisect(a) => run_bisect(a),
    }
}

fn run_branch(args: &HistoryBranchArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let mut session = SessionHistory::open(&dir, "neume-cli").map_err(session_history_err)?;
    session
        .branch_jam(&args.name, parse_rev(&args.at)?)
        .map_err(session_history_err)?;
    Ok(())
}

fn run_merge(args: &HistoryMergeArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let mut session = SessionHistory::open(&dir, &args.author).map_err(session_history_err)?;
    let outcome = session
        .merge_take(&args.branch)
        .map_err(session_history_err)?;
    println!("merge conflicts: {}", outcome.conflicts.len());
    Ok(())
}

fn run_blame_bar(args: &HistoryBlameBarArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let session = SessionHistory::open(&dir, "neume-cli").map_err(session_history_err)?;
    let revision = session.blame_bar(args.bar).map_err(session_history_err)?;
    println!("{}", revision.object_id());
    Ok(())
}

fn run_bisect(args: &HistoryBisectArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let history = History::open(&dir).map_err(history_err)?;
    let revision = history
        .bisect(parse_rev(&args.good)?, parse_rev(&args.bad)?, |schema| {
            schema.has_vertex(&args.vertex)
        })
        .map_err(history_err)?;
    println!("{}", revision.object_id());
    Ok(())
}

fn run_olog(args: &HistoryOlogArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
    let a = parse_rev(&args.a)?;
    let b = parse_rev(&args.b)?;
    if let Some(base) = h.merge_base(a, b).map_err(history_err)? {
        println!("{}", base.object_id());
    }
    Ok(())
}

fn run_is_ancestor(args: &HistoryIsAncestorArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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
            label_suffix(e.name.as_ref())
        );
    }
    for e in &d.removed_edges {
        println!(
            "- edge {} -> {} [{}{}]",
            e.src.as_str(),
            e.tgt.as_str(),
            e.kind.as_str(),
            label_suffix(e.name.as_ref())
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

fn label_suffix(name: Option<&panproto_gat::Name>) -> String {
    match name {
        Some(n) => format!(":{}", n.as_str()),
        None => String::new(),
    }
}

/// Resolve the history directory from an explicit override or by walking
/// upward from the process working directory.
fn resolve_history_dir(explicit: Option<&Path>) -> Result<PathBuf, CliError> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }
    let cwd = std::env::current_dir()?;
    resolve_history_dir_from(None, &cwd)
}

fn resolve_history_dir_from(explicit: Option<&Path>, cwd: &Path) -> Result<PathBuf, CliError> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }

    for ancestor in cwd.ancestors() {
        let candidate = ancestor.join(".neume-history");
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }

    Err(CliError::Usage(format!(
        "no history found (looked for .neume-history from {} upward); pass --dir",
        cwd.display()
    )))
}

fn parse_rev(hex: &str) -> Result<Revision, CliError> {
    let id = ObjectId::from_str(hex)
        .map_err(|e| CliError::Output(format!("invalid revision `{hex}`: {e}")))?;
    Ok(Revision::from_object_id(id))
}

fn run_blame(args: &HistoryBlameArgs) -> Result<(), CliError> {
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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
    let dir = resolve_history_dir(args.dir.as_deref())?;
    let h = History::open(&dir).map_err(history_err)?;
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

#[allow(clippy::needless_pass_by_value)]
fn history_err(e: neume_history::HistoryError) -> CliError {
    CliError::Output(e.to_string())
}

#[allow(clippy::needless_pass_by_value)]
fn session_history_err(e: neume_history::session::SessionHistoryError) -> CliError {
    CliError::Output(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_dir_discovery_finds_nearest_ancestor() {
        let root = tempfile::tempdir().unwrap();
        let history = root.path().join(".neume-history");
        let nested = root.path().join("project").join("movement");
        std::fs::create_dir(&history).unwrap();
        std::fs::create_dir_all(&nested).unwrap();

        assert_eq!(resolve_history_dir_from(None, &nested).unwrap(), history);
    }

    #[test]
    fn explicit_history_dir_overrides_discovery() {
        let root = tempfile::tempdir().unwrap();
        let discovered = root.path().join(".neume-history");
        let explicit = root.path().join("elsewhere");
        std::fs::create_dir(&discovered).unwrap();

        assert_eq!(
            resolve_history_dir_from(Some(&explicit), root.path()).unwrap(),
            explicit
        );
    }

    #[test]
    fn missing_history_reports_search_origin() {
        let root = tempfile::tempdir().unwrap();
        let error = resolve_history_dir_from(None, root.path()).unwrap_err();
        let CliError::Usage(message) = error else {
            panic!("expected usage error");
        };
        assert!(message.contains(&root.path().display().to_string()));
        assert!(message.contains("pass --dir"));
    }
}
