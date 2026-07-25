//! Library half of the `neume` command-line tool.
//!
//! The binary in `src/main.rs` is a thin shell over the public types
//! and functions defined here. Splitting this way lets the integration
//! tests exercise the same code paths without re-running the binary.

#![doc(html_root_url = "https://docs.rs/neume-cli/0.1.0")]

pub mod check;
pub mod completions;
pub mod convert;
pub mod diff_project;
pub mod export;
pub mod genres;
pub mod gui;
pub mod history;
pub mod lenses;
pub mod load_project;
pub mod man;
pub mod meta;
pub mod meter;
pub mod midi;
pub mod olog;
pub mod parse;
pub mod play;
pub mod plugin;
mod progress;
pub mod project;
pub mod recipes;
pub mod replay;
pub mod save_project;
pub mod source;
pub mod tunings;

use clap::{Parser, Subcommand};

/// Top-level CLI for the `neume` binary.
#[derive(Parser, Debug)]
#[command(
    name = "neume",
    about = "Composable composition + live performance environment.",
    version
)]
pub struct Cli {
    /// Suppress progress and continuously updating status output.
    #[arg(long, global = true, conflicts_with = "verbose")]
    pub quiet: bool,
    /// Emit periodic progress as newline-delimited status records.
    #[arg(long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// The set of subcommands available on the `neume` binary.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Check scheduled voices against a named multi-voice rule set.
    #[command(
        after_help = "EXAMPLES:\n  neume check song.neu\n  neume check song.neu --rules chorale_voice_leading"
    )]
    Check(check::CheckArgs),
    /// Parse a `.neu` file and report whether the source is well-formed.
    #[command(after_help = "EXAMPLES:\n  neume parse song.neu\n  neume parse -")]
    Parse(parse::ParseArgs),
    /// Parse a `.neu` file and emit canonical source.
    #[command(after_help = "EXAMPLES:\n  neume unparse song.neu\n  neume unparse -")]
    Unparse(parse::UnparseArgs),
    /// Render a JSON-shaped pattern to a target file format.
    #[command(
        after_help = "EXAMPLES:\n  neume export -i song.neu -o song.mid -f midi\n  neume export -i song.neu -o score.musicxml -f musicxml"
    )]
    Export(export::ExportArgs),
    /// Translate source between music DSLs (lilypond, abc, neume, ...).
    #[command(
        after_help = "EXAMPLES:\n  neume convert --from lilypond --to abc score.ly\n  neume convert --from neume --to tidal song.neu"
    )]
    Convert(convert::ConvertArgs),
    /// List or print named genres.
    #[command(after_help = "EXAMPLES:\n  neume genres list\n  neume genres show ambient")]
    Genres(genres::GenresArgs),
    /// List or print per-axis named recipes.
    #[command(
        after_help = "EXAMPLES:\n  neume recipes list --axis pitch\n  neume recipes show twelve_tet --axis pitch"
    )]
    Recipes(recipes::RecipesArgs),
    /// List, inspect, or import tuning tables.
    #[command(after_help = "EXAMPLES:\n  neume tunings list\n  neume tunings import scale.scl")]
    Tunings(tunings::TuningsArgs),
    /// Play a `.neu` file live through the built-in synth + audio output.
    #[command(
        after_help = "EXAMPLES:\n  neume play song.neu\n  neume play song.neu --render-to out.wav"
    )]
    Play(play::PlayArgs),
    /// Print the program's tempo automation map.
    #[command(after_help = "EXAMPLES:\n  neume meta song.neu\n  neume meta -")]
    Meta(meta::MetaArgs),
    /// Inspect VST3 / CLAP plugin bundles.
    #[command(
        after_help = "EXAMPLES:\n  neume plugin list synth.vst3\n  neume plugin params synth.vst3 CLASS_ID"
    )]
    Plugin(plugin::PluginArgs),
    /// Manage `.neume-project` snapshots.
    #[command(
        after_help = "EXAMPLES:\n  neume project save song.neu -o song.neume-project\n  neume project diff before.neume-project after.neume-project"
    )]
    Project(project::ProjectArgs),
    /// List plugin classes inside a VST3 bundle or CLAP entry.
    #[command(hide = true)]
    PluginList(plugin::PluginListArgs),
    /// List parameters exposed by a plugin class.
    #[command(hide = true)]
    PluginParams(plugin::PluginParamsArgs),
    /// Analyze loudness or stream live meter readouts.
    ///
    /// Supports offline LUFS / true-peak analysis of a WAV file and
    /// one-line realtime readouts during a live session.
    #[command(
        after_help = "EXAMPLES:\n  neume meter --master mix.wav\n  neume meter --analyze song.neu"
    )]
    Meter(meter::MeterArgs),
    /// Capture a `.neu` file's default project state.
    ///
    /// Writes the captured state to a `.neume-project` JSON file.
    #[command(hide = true)]
    SaveProject(save_project::SaveProjectArgs),
    /// Load and apply a `.neume-project` file.
    ///
    /// Locates its `.neu` source and applies the saved overrides
    /// through a fresh runtime.
    #[command(hide = true)]
    LoadProject(load_project::LoadProjectArgs),
    /// Print a human-readable diff between two `.neume-project` files.
    #[command(hide = true)]
    DiffProject(diff_project::DiffProjectArgs),
    /// MIDI port helpers (list-inputs / list-outputs).
    #[command(after_help = "EXAMPLES:\n  neume midi list-inputs\n  neume midi list-outputs")]
    Midi(midi::MidiArgs),
    /// Open one track's native plugin GUI.
    ///
    /// Boots the live runtime, opens the named track's plugin view,
    /// and waits until the window closes or the user sends SIGINT.
    #[command(after_help = "EXAMPLES:\n  neume gui song.neu lead")]
    Gui(gui::GuiArgs),
    /// Inspect the workspace olog: emit DOT or list concept names.
    #[command(after_help = "EXAMPLES:\n  neume olog concepts\n  neume olog dot --theories")]
    Olog(olog::OlogArgs),
    /// Inspect a panproto-vcs-backed composition history.
    #[command(
        after_help = "EXAMPLES:\n  neume history log\n  neume history diff --from REV1 --to REV2"
    )]
    History(history::HistoryArgs),
    /// Enumerate the panproto-lens-backed lens registry.
    #[command(after_help = "EXAMPLES:\n  neume lenses list")]
    Lenses(lenses::LensesArgs),
    /// Replay a recorded performance and write a deterministic MIDI rendering.
    #[command(
        after_help = "EXAMPLES:\n  neume replay set.neume-perf --source song.neu -o replay.mid"
    )]
    Replay(replay::ReplayArgs),
    /// Generate a shell completion script on standard output.
    #[command(after_help = "EXAMPLES:\n  neume completions bash\n  neume completions zsh > _neume")]
    Completions(completions::CompletionsArgs),
    /// Generate manual pages for the full command tree.
    #[command(after_help = "EXAMPLES:\n  neume man --dir ./man")]
    Man(man::ManArgs),
}

/// Errors surfaced by the CLI library.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// Failure parsing the input pattern JSON.
    #[error("input pattern JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    /// Failure reading or writing files.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Failure writing a MIDI file.
    #[error("MIDI write error: {0}")]
    Midi(#[from] neume_output::MidiWriteError),
    /// Failure writing a MusicXML file.
    #[error("MusicXML write error: {0}")]
    MusicXml(#[from] neume_output::MusicXmlError),
    /// The supplied source did not parse as valid neume DSL.
    #[error("source contains parse errors")]
    ParseFailure,
    /// An `import` in the `.neu` source could not be resolved (missing
    /// module file, unparsable module, or a circular import chain).
    #[error("import resolution error: {0}")]
    ImportResolution(#[from] neume_dsl::resolver::ResolverError),
    /// `genres show` could not resolve the requested name.
    #[error("unknown genre `{name}`")]
    UnknownGenre {
        /// The name the user asked for.
        name: String,
    },
    /// `recipes show` could not resolve the requested recipe name.
    #[error("unknown recipe `{name}`")]
    UnknownRecipe {
        /// The name the user asked for.
        name: String,
    },
    /// `tunings show` could not resolve the requested table name.
    #[error("unknown tuning `{name}`")]
    UnknownTuning {
        /// The name the user asked for.
        name: String,
    },
    /// `genres compose` was called with no genre names.
    #[error("genres compose requires at least one genre name")]
    ComposeRequiresNames,
    /// `compose_genres` failed during composition.
    #[error(transparent)]
    Compose(#[from] neume_genres::ComposeError),
    /// `neume_dsl::schedule` failed materialising the parsed program.
    #[error(transparent)]
    Schedule(neume_dsl::ScheduleError),
    /// The `.neu` file declared no voices at all.
    #[error("`.neu` input declared no voices")]
    NoVoices,
    /// The `.neu` file declared multiple voices and `--track-name` was not supplied.
    #[error(
        "`.neu` input declared multiple voices ({available:?}); pass `--track-name <NAME>` to pick one"
    )]
    AmbiguousVoice {
        /// Voice names present in the program.
        available: Vec<String>,
    },
    /// `--track-name` did not match any scheduled voice in the program.
    #[error("voice `{name}` not declared in the `.neu` input")]
    UnknownVoice {
        /// The requested name.
        name: String,
    },
    /// `from_program` returned a session-build error not covered by
    /// the specific variants above (e.g. circular group, unknown
    /// group member).
    #[error("session build error: {0}")]
    FromProgram(String),
    /// Generic foreign-DSL output error (currently used by Lilypond emission).
    #[error("output error: {0}")]
    Output(String),
    /// Invalid flag combination or argument value (usage error).
    #[error("usage error: {0}")]
    Usage(String),
    /// Live or offline runtime failure.
    #[error("runtime error: {0}")]
    Runtime(String),
    /// Plugin host / bundle load failure.
    #[error("plugin host error: {0}")]
    Plugin(String),
    /// Exit with `code` and no printed message (shell predicate such as
    /// `history is-ancestor`). The `main` shell exits with the carried
    /// code without printing an `error:` line.
    #[error("")]
    SilentExit(i32),
}

/// Dispatch a parsed [`Cli`] to the appropriate subcommand handler.
pub fn run(cli: &Cli) -> Result<(), CliError> {
    let Some(command) = &cli.command else {
        println!(
            "neume: composable composition and live performance\n\
             Start with: neume play FILE, neume parse FILE, neume export ..., \
             neume convert ..., or neume genres list\n\
             Learn more: neume --help\n\
             Shell setup: neume completions <SHELL>"
        );
        return Ok(());
    };
    match command {
        Command::Check(args) => check::run(args),
        Command::Parse(args) => parse::run(args),
        Command::Unparse(args) => parse::run_unparse(args),
        Command::Export(args) => export::run(args),
        Command::Convert(args) => convert::run(args),
        Command::Genres(args) => genres::run(args),
        Command::Recipes(args) => recipes::run(args),
        Command::Tunings(args) => tunings::run(args),
        Command::Play(args) => play::run_with_output(args, cli.quiet, cli.verbose),
        Command::Meta(args) => meta::run(args),
        Command::Plugin(args) => plugin::run(args),
        Command::Project(args) => project::run(args),
        Command::PluginList(args) => plugin::run_list(args),
        Command::PluginParams(args) => plugin::run_params(args),
        Command::Meter(args) => meter::run_with_output(args, cli.quiet, cli.verbose),
        Command::SaveProject(args) => save_project::run(args),
        Command::LoadProject(args) => load_project::run(args),
        Command::DiffProject(args) => diff_project::run(args),
        Command::Midi(args) => midi::run(args),
        Command::Gui(args) => gui::run(args),
        Command::Olog(args) => olog::run(args),
        Command::History(args) => history::run(args),
        Command::Lenses(args) => lenses::run(args),
        Command::Replay(args) => replay::run(args),
        Command::Completions(args) => completions::run(args),
        Command::Man(args) => man::run(args),
    }
}

#[cfg(test)]
mod command_structure_tests {
    use super::*;
    use clap::CommandFactory;

    fn root_help() -> String {
        let mut bytes = Vec::new();
        Cli::command().write_long_help(&mut bytes).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn root_help_exposes_groups_and_hides_legacy_flat_commands() {
        let help = root_help();
        assert!(help.contains("plugin"));
        assert!(help.contains("project"));
        for hidden in [
            "plugin-list",
            "plugin-params",
            "save-project",
            "load-project",
            "diff-project",
        ] {
            assert!(!help.contains(hidden), "{hidden} leaked into root help");
        }
    }

    #[test]
    fn grouped_and_legacy_forms_parse_to_the_same_argument_types() {
        let grouped = Cli::try_parse_from(["neume", "plugin", "list", "example.vst3"]).unwrap();
        assert!(matches!(
            grouped.command,
            Some(Command::Plugin(plugin::PluginArgs {
                action: plugin::PluginCommand::List(_)
            }))
        ));
        let legacy = Cli::try_parse_from(["neume", "plugin-list", "example.vst3"]).unwrap();
        assert!(matches!(legacy.command, Some(Command::PluginList(_))));

        let grouped = Cli::try_parse_from([
            "neume",
            "project",
            "diff",
            "before.neume-project",
            "after.neume-project",
        ])
        .unwrap();
        assert!(matches!(
            grouped.command,
            Some(Command::Project(project::ProjectArgs {
                action: project::ProjectCommand::Diff(_)
            }))
        ));
        let legacy = Cli::try_parse_from([
            "neume",
            "diff-project",
            "before.neume-project",
            "after.neume-project",
        ])
        .unwrap();
        assert!(matches!(legacy.command, Some(Command::DiffProject(_))));
    }

    #[test]
    fn no_subcommand_runs_the_curated_orientation_path() {
        run(&Cli {
            quiet: false,
            verbose: false,
            command: None,
        })
        .unwrap();
    }

    #[test]
    fn generated_man_tree_includes_root_groups_and_nested_actions() {
        let dir = tempfile::tempdir().unwrap();
        man::run(&man::ManArgs {
            dir: dir.path().to_owned(),
        })
        .unwrap();
        for page in [
            "neume.1",
            "neume-plugin.1",
            "neume-plugin-list.1",
            "neume-project.1",
            "neume-project-save.1",
        ] {
            let text = std::fs::read_to_string(dir.path().join(page)).unwrap();
            assert!(text.starts_with(".TH"), "{page} is not a troff man page");
        }
    }

    #[test]
    fn representative_help_pages_include_examples() {
        for command in ["parse", "play", "export"] {
            let error = Cli::try_parse_from(["neume", command, "--help"]).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
            assert!(
                error.to_string().contains("EXAMPLES:"),
                "{command}: {error}"
            );
        }
    }

    fn assert_visible_leaves_have_examples(command: &clap::Command, path: &mut Vec<String>) {
        for child in command
            .get_subcommands()
            .filter(|child| !child.is_hide_set())
        {
            path.push(child.get_name().to_owned());
            let has_visible_children = child
                .get_subcommands()
                .any(|grandchild| !grandchild.is_hide_set());
            if has_visible_children {
                assert_visible_leaves_have_examples(child, path);
            } else {
                let examples = child
                    .get_after_help()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                assert!(
                    examples.contains("EXAMPLES:"),
                    "visible leaf `{}` lacks an EXAMPLES block",
                    path.join(" ")
                );
            }
            path.pop();
        }
    }

    #[test]
    fn every_visible_leaf_help_page_has_examples() {
        assert_visible_leaves_have_examples(&Cli::command(), &mut vec!["neume".to_owned()]);
    }

    #[test]
    fn representative_nested_help_pages_render_examples() {
        for args in [
            &["neume", "genres", "list", "--help"][..],
            &["neume", "plugin", "params", "--help"][..],
            &["neume", "project", "save", "--help"][..],
            &["neume", "history", "bisect", "--help"][..],
        ] {
            let error = Cli::try_parse_from(args).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
            assert!(error.to_string().contains("EXAMPLES:"), "{error}");
        }
    }

    #[test]
    fn quiet_and_verbose_are_mutually_exclusive_globals() {
        let error =
            Cli::try_parse_from(["neume", "--quiet", "--verbose", "genres", "list"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
    }
}
