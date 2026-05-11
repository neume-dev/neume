//! `neume parse FILE.neu` and `neume unparse FILE.neu` subcommands.

use std::path::PathBuf;

use clap::Args;

use crate::CliError;

/// `neume parse FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct ParseArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
    /// Print the walked AST as JSON instead of a one-line summary.
    #[arg(long = "json")]
    pub json: bool,
}

/// Parse `args.file` and either summarise it or dump the walked AST.
/// Parse / schedule failures are rendered as Rust-style diagnostics
/// with row, column, source snippet, and "did you mean …?" hints.
pub fn run(args: &ParseArgs) -> Result<(), CliError> {
    let source = std::fs::read_to_string(&args.file)?;
    let path_str = args.file.to_string_lossy().to_string();
    let prog = match neume_dsl::parse(&source) {
        Ok(p) => p,
        Err(e) => {
            let diag = neume_dsl::diagnostic::Diagnostic::from_walk_error(
                &e, &source, &path_str,
            );
            eprintln!("{}", diag.render());
            return Err(CliError::ParseFailure);
        }
    };
    if args.json {
        let json = serde_json::to_string_pretty(&prog)?;
        println!("{json}");
    } else {
        println!(
            "{}: parsed {} byte(s); {} statement(s)",
            args.file.display(),
            source.len(),
            prog.statements.len()
        );
        print_summary_with_path(&prog, &source, &path_str);
    }
    Ok(())
}

/// Print a per-feature summary: metadata, voices, sections, cues,
/// modulations, automations, constraints, macros, modules, sends.
///
/// The summary is best-effort: forms that the parser accepts but the
/// schedule rejects (e.g. an unschedulable voice body) surface as an
/// error and we degrade to the structural counts from the AST.
fn print_summary_with_path(prog: &neume_dsl::Program, source: &str, path: &str) {
    print_summary_inner(prog, Some((source, path)));
}

fn print_summary_inner(prog: &neume_dsl::Program, src: Option<(&str, &str)>) {
    use neume_dsl::Stmt;

    // Structural counts from the raw AST (always available, even when
    // the schedule fails).
    let mut directives = 0;
    let mut constraints = 0;
    let mut macros_n = 0;
    let mut modules = 0;
    let mut imports = 0;
    let mut exports = 0;
    let mut buses = 0;
    let mut voices = 0;
    let mut sections = 0;
    let mut loops = 0;
    let mut lenses_short = 0;
    let mut lenses_long = 0;
    let mut cue_decls = 0;
    let mut on_cue_decls = 0;
    let mut mod_decls = 0;
    for s in &prog.statements {
        match s {
            Stmt::Directive { .. } => directives += 1,
            Stmt::ConstraintDecl { .. } => constraints += 1,
            Stmt::MacroDecl { .. } => macros_n += 1,
            Stmt::ModuleDecl { .. } => modules += 1,
            Stmt::ImportDecl { .. } => imports += 1,
            Stmt::ExportDecl { .. } => exports += 1,
            Stmt::BusDecl { .. } => buses += 1,
            Stmt::VoiceDecl { .. } => voices += 1,
            Stmt::SectionDecl { .. } => sections += 1,
            Stmt::LoopDecl { .. } => loops += 1,
            Stmt::LensDecl {
                body: neume_dsl::ast::LensBody::Short { .. },
                ..
            } => lenses_short += 1,
            Stmt::LensDecl {
                body: neume_dsl::ast::LensBody::Long { .. },
                ..
            } => lenses_long += 1,
            Stmt::CueDecl { .. } => cue_decls += 1,
            Stmt::OnCueDecl { .. } => on_cue_decls += 1,
            Stmt::ModDecl { .. } => mod_decls += 1,
            _ => {}
        }
    }
    println!("  declarations:");
    println!("    directives        {directives}");
    println!("    buses             {buses}");
    println!("    voices            {voices}");
    println!("    sections          {sections}  loops {loops}");
    println!("    lenses            {lenses_short} short  {lenses_long} long");
    println!("    cues              {cue_decls} triggers, {on_cue_decls} handlers");
    println!("    modulations       {mod_decls}");
    println!("    constraints       {constraints}");
    println!("    macros            {macros_n}");
    println!("    modules           {modules}");
    println!("    import/export     {imports} import, {exports} export");

    // Schedule-evaluated counts (metadata, theory overrides,
    // automation plans, modulation plans, pre-evaluated cues).
    match neume_dsl::schedule(prog) {
        Ok(sched) => {
            if !sched.title.is_empty()
                || !sched.composer.is_empty()
                || !sched.album.is_empty()
            {
                println!("  metadata:");
                if !sched.title.is_empty() {
                    println!("    title             {}", sched.title);
                }
                if !sched.composer.is_empty() {
                    println!("    composer          {}", sched.composer);
                }
                if !sched.album.is_empty() {
                    println!("    album             {}", sched.album);
                }
            }
            if !sched.key.is_empty() || !sched.scale.is_empty() || !sched.root.is_empty()
            {
                println!("  theory annotations:");
                if !sched.key.is_empty() {
                    println!("    @key              {}", sched.key);
                }
                if !sched.scale.is_empty() {
                    println!("    @scale            {}", sched.scale);
                }
                if !sched.root.is_empty() {
                    println!("    @root             {}", sched.root);
                }
            }
            let theory_overrides: Vec<&neume_dsl::SectionPlan> = sched
                .sections
                .iter()
                .filter(|p| p.theory_override.is_some())
                .collect();
            if !theory_overrides.is_empty() {
                println!("  section theory overrides:");
                for p in theory_overrides {
                    if let Some((axis, recipe)) = &p.theory_override {
                        println!("    '{}'  {axis} -> {recipe}", p.name);
                    }
                }
            }
            if !sched.automations.is_empty() {
                println!("  automation plans:");
                for (name, plan) in &sched.automations {
                    println!(
                        "    {name:16}  curve={} from {} to {} span_ticks={} cc={}",
                        plan.curve,
                        plan.from,
                        plan.to,
                        plan.span_ticks,
                        plan.cc
                    );
                }
            }
            if !sched.modulations.is_empty() {
                println!("  LFO modulations:");
                for (name, plan) in &sched.modulations {
                    println!(
                        "    {name:16}  shape={} freq={}Hz depth={} cc={} ch={}",
                        plan.shape,
                        plan.freq_hz,
                        plan.depth,
                        plan.cc,
                        plan.channel
                    );
                }
            }
            if !sched.cues.is_empty() || !sched.cue_triggers.is_empty() {
                println!("  cue table:");
                for name in sched.cues.keys() {
                    let has_trigger = sched.cue_triggers.contains_key(name);
                    let arrow = if has_trigger { "auto" } else { "manual" };
                    println!("    '{name}'  ({arrow})");
                }
                for name in sched.cue_triggers.keys() {
                    if !sched.cues.contains_key(name) {
                        println!("    '{name}'  (trigger only, no handler)");
                    }
                }
            }
        }
        Err(e) => {
            if let Some((source, path)) = src {
                let diag = neume_dsl::diagnostic::Diagnostic::from_schedule_error(
                    &e,
                    Some(prog),
                    source,
                    path,
                );
                println!();
                for line in diag.render().lines() {
                    println!("  {line}");
                }
            } else {
                println!("  schedule: failed ({e})");
            }
        }
    }
}

/// `neume unparse FILE.neu` arguments.
#[derive(Args, Debug)]
pub struct UnparseArgs {
    /// Path to a `.neu` source file.
    pub file: PathBuf,
}

/// Parse a `.neu` file then emit canonical source.
pub fn run_unparse(args: &UnparseArgs) -> Result<(), CliError> {
    let source = std::fs::read_to_string(&args.file)?;
    let prog = neume_dsl::parse(&source).map_err(|e| {
        eprintln!("parse error in {}: {e}", args.file.display());
        CliError::ParseFailure
    })?;
    print!("{}", neume_dsl::unparse(&prog));
    Ok(())
}
