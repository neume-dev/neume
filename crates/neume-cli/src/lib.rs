//! Library half of the `neume` command-line tool.
//!
//! The binary in `src/main.rs` is a thin shell over the public types
//! and functions defined here. Splitting this way lets the integration
//! tests exercise the same code paths without re-running the binary.

#![doc(html_root_url = "https://docs.rs/neume-cli/0.1.0")]

pub mod convert;
pub mod diff_project;
pub mod export;
pub mod genres;
pub mod gui;
pub mod history;
pub mod lenses;
pub mod load_project;
pub mod meta;
pub mod meter;
pub mod midi;
pub mod olog;
pub mod parse;
pub mod play;
pub mod plugin;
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
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// The set of subcommands available on the `neume` binary.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Parse a `.neu` file and report whether the source is well-formed.
    Parse(parse::ParseArgs),
    /// Parse a `.neu` file and emit canonical source.
    Unparse(parse::UnparseArgs),
    /// Render a JSON-shaped pattern to a target file format.
    Export(export::ExportArgs),
    /// Translate source between music DSLs (lilypond, abc, neume, ...).
    Convert(convert::ConvertArgs),
    /// List or print named genres.
    Genres(genres::GenresArgs),
    /// List or print per-axis named recipes.
    Recipes(recipes::RecipesArgs),
    /// List, inspect, or import tuning tables.
    Tunings(tunings::TuningsArgs),
    /// Play a `.neu` file live through the built-in synth + audio output.
    Play(play::PlayArgs),
    /// Print the program's tempo automation map.
    Meta(meta::MetaArgs),
    /// List plugin classes inside a VST3 bundle or CLAP entry.
    PluginList(plugin::PluginListArgs),
    /// List parameters exposed by a plugin class.
    PluginParams(plugin::PluginParamsArgs),
    /// Analyze loudness or stream live meter readouts.
    ///
    /// Supports offline LUFS / true-peak analysis of a WAV file and
    /// one-line realtime readouts during a live session.
    Meter(meter::MeterArgs),
    /// Capture a `.neu` file's default project state.
    ///
    /// Writes the captured state to a `.neume-project` JSON file.
    SaveProject(save_project::SaveProjectArgs),
    /// Load and apply a `.neume-project` file.
    ///
    /// Locates its `.neu` source and applies the saved overrides
    /// through a fresh runtime.
    LoadProject(load_project::LoadProjectArgs),
    /// Print a human-readable diff between two `.neume-project` files.
    DiffProject(diff_project::DiffProjectArgs),
    /// MIDI port helpers (list-inputs / list-outputs).
    Midi(midi::MidiArgs),
    /// Open one track's native plugin GUI.
    ///
    /// Boots the live runtime, opens the named track's plugin view,
    /// and waits until the window closes or the user sends SIGINT.
    Gui(gui::GuiArgs),
    /// Inspect the workspace olog: emit DOT or list concept names.
    Olog(olog::OlogArgs),
    /// Inspect a panproto-vcs-backed composition history.
    History(history::HistoryArgs),
    /// Enumerate the panproto-lens-backed lens registry.
    Lenses(lenses::LensesArgs),
    /// Replay a recorded performance and write a deterministic MIDI rendering.
    Replay(replay::ReplayArgs),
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
    match &cli.command {
        Command::Parse(args) => parse::run(args),
        Command::Unparse(args) => parse::run_unparse(args),
        Command::Export(args) => export::run(args),
        Command::Convert(args) => convert::run(args),
        Command::Genres(args) => genres::run(args),
        Command::Recipes(args) => recipes::run(args),
        Command::Tunings(args) => tunings::run(args),
        Command::Play(args) => play::run(args),
        Command::Meta(args) => meta::run(args),
        Command::PluginList(args) => plugin::run_list(args),
        Command::PluginParams(args) => plugin::run_params(args),
        Command::Meter(args) => meter::run(args),
        Command::SaveProject(args) => save_project::run(args),
        Command::LoadProject(args) => load_project::run(args),
        Command::DiffProject(args) => diff_project::run(args),
        Command::Midi(args) => midi::run(args),
        Command::Gui(args) => gui::run(args),
        Command::Olog(args) => olog::run(args),
        Command::History(args) => history::run(args),
        Command::Lenses(args) => lenses::run(args),
        Command::Replay(args) => replay::run(args),
    }
}
