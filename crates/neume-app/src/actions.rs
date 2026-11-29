//! Portable metadata shared by native command discovery and application clients.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

/// Groups the catalog by the user's task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    /// Source editing, history, compilation, and disk access.
    Document,
    /// Navigation and workbench presentation.
    Workbench,
    /// Playback, clocks, clips, and cues.
    Transport,
    /// Mixer, sends, routing, and automation.
    Mixer,
    /// Musical structure, theory, and provenance inspection.
    Inspection,
    /// Project and snapshot operations.
    Project,
    /// Audio device and recording operations.
    Audio,
    /// External MIDI devices and routing.
    Midi,
    /// Synth programs and native plugins.
    Instrument,
    /// Output files and foreign representations.
    Export,
}

/// Value kind for a discoverable positional argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "choices", rename_all = "snake_case")]
pub enum ActionArgumentKind {
    /// A free text token.
    Text,
    /// A file path.
    Path,
    /// An unsigned integer.
    Unsigned,
    /// A numeric value.
    Number,
    /// A meter written as `N/M`.
    Meter,
    /// Preferred literal spellings to show in suggestions.
    Choice(&'static [&'static str]),
}

/// One positional argument as shown by command discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ActionArgument {
    /// Display name.
    pub name: &'static str,
    /// Value kind.
    pub kind: ActionArgumentKind,
    /// Whether the value can be omitted.
    pub optional: bool,
}

/// Argument discovery for the textual command and a typed palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "schema", rename_all = "snake_case")]
pub enum ActionArguments {
    /// The command takes no arguments.
    None,
    /// Arguments have a fixed positional schema.
    Positional(&'static [ActionArgument]),
    /// One DSL expression, including its original quotes and spacing.
    Expression,
    /// The native handler owns additional forms, flags, or argument grammar.
    NativeSyntax(&'static str),
}

impl ActionArguments {
    /// Compact argument hint for use after the command name.
    #[must_use]
    pub fn hint(self) -> Option<Cow<'static, str>> {
        match self {
            Self::None => None,
            Self::Expression => Some(Cow::Borrowed("EXPR")),
            Self::NativeSyntax(syntax) => Some(Cow::Borrowed(syntax)),
            Self::Positional(arguments) => Some(Cow::Owned(
                arguments
                    .iter()
                    .map(|argument| {
                        let text = match argument.kind {
                            ActionArgumentKind::Choice(choices) => Cow::Owned(choices.join("|")),
                            _ => Cow::Borrowed(argument.name),
                        };
                        if argument.optional {
                            format!("[{text}]")
                        } else {
                            text.into_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            )),
        }
    }
}

/// High-level transport use cases available to the typed application port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportAction {
    /// Start playback.
    Play,
    /// Stop playback.
    Stop,
}

/// Where a client can execute the catalog entry today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "action", rename_all = "snake_case")]
pub enum ActionRoute {
    /// A typed application transport operation.
    Transport(TransportAction),
    /// A terminal action, possibly with a different future portable equivalent.
    Native,
    /// A terminal presentation action.
    Presentation,
}

/// Runtime state needed to explain whether an action can be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionContext {
    /// Whether the current draft has unsaved edits.
    pub source_modified: bool,
    /// Whether the terminal has a usable schedule.
    pub has_schedule: bool,
    /// Whether the terminal has an attached live runtime.
    pub has_runtime: bool,
    /// Whether a typed application source load is awaiting its receipt.
    pub source_commit_pending: bool,
}

/// Consumer whose availability is being queried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionSurface {
    /// Existing terminal command bar.
    Terminal,
    /// Typed application client.
    Application,
}

/// Reason shown to a user when an action cannot run on the selected surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionReason {
    /// The destructive unforced command needs the draft saved.
    UnsavedSource,
    /// The command requires an available schedule.
    NoSchedule,
    /// The command requires a running native session.
    NoRuntime,
    /// The application awaits the runtime's source-replacement receipt.
    SourceCommitPending,
    /// A native command has no typed application route yet.
    NoApplicationRoute,
    /// The action affects terminal presentation only.
    TerminalPresentation,
}

impl ActionReason {
    /// Human-readable explanation for command discovery.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::UnsavedSource => "save your draft or use the forced command",
            Self::NoSchedule => "compile a source with a schedule first",
            Self::NoRuntime => "start a live session first",
            Self::SourceCommitPending => "wait for the source to reach the runtime",
            Self::NoApplicationRoute => "available through the native command bar",
            Self::TerminalPresentation => "available in the terminal workbench",
        }
    }
}

/// Availability reported to the selected consumer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum ActionAvailability {
    /// The action can run in the current context.
    Enabled,
    /// Current state blocks a supported action.
    Disabled(ActionReason),
    /// The selected surface cannot run this action.
    Unavailable(ActionReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum NativeRequirement {
    None,
    CleanSource,
    Schedule,
    Runtime,
}

/// One built-in command's stable identity, help, and availability metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ActionDefinition {
    /// Stable identity independent of how the command was spelled.
    pub id: ActionId,
    /// Canonical textual command.
    pub command: &'static str,
    /// Alternative names accepted by the same handler.
    pub aliases: &'static [&'static str],
    /// Human-readable label for a command palette.
    pub label: &'static str,
    /// Explanation of the command's effect.
    pub description: &'static str,
    /// Group used to organize command discovery.
    pub category: ActionCategory,
    /// Discoverable argument information.
    pub arguments: ActionArguments,
    /// Native bindings known to invoke this same action.
    pub default_shortcuts: &'static [&'static str],
    /// Executable surface for this action.
    pub route: ActionRoute,
    native_requirement: NativeRequirement,
}

impl ActionDefinition {
    /// Explain the action's availability in the current front end.
    #[must_use]
    pub const fn availability(
        self,
        surface: ActionSurface,
        context: ActionContext,
    ) -> ActionAvailability {
        match surface {
            ActionSurface::Terminal => match self.native_requirement {
                NativeRequirement::CleanSource if context.source_modified => {
                    ActionAvailability::Disabled(ActionReason::UnsavedSource)
                }
                NativeRequirement::Schedule if !context.has_schedule => {
                    ActionAvailability::Disabled(ActionReason::NoSchedule)
                }
                NativeRequirement::Runtime if !context.has_runtime => {
                    ActionAvailability::Disabled(ActionReason::NoRuntime)
                }
                _ => ActionAvailability::Enabled,
            },
            ActionSurface::Application => match self.route {
                ActionRoute::Transport(_) if context.source_commit_pending => {
                    ActionAvailability::Disabled(ActionReason::SourceCommitPending)
                }
                ActionRoute::Transport(_) => ActionAvailability::Enabled,
                ActionRoute::Native => {
                    ActionAvailability::Unavailable(ActionReason::NoApplicationRoute)
                }
                ActionRoute::Presentation => {
                    ActionAvailability::Unavailable(ActionReason::TerminalPresentation)
                }
            },
        }
    }
}

const fn argument(name: &'static str, kind: ActionArgumentKind) -> ActionArgument {
    ActionArgument {
        name,
        kind,
        optional: false,
    }
}

const fn optional(name: &'static str, kind: ActionArgumentKind) -> ActionArgument {
    ActionArgument {
        name,
        kind,
        optional: true,
    }
}

macro_rules! action_catalog {
    ($( $id:ident => $command:literal, [$($alias:literal),*], $label:literal, $description:literal,
        $category:ident, $arguments:expr, $requirement:ident, $route:expr, [$($shortcut:literal),*]; )+) => {
        /// Stable identities of the built-in actions.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum ActionId {
            $(#[doc = $description] $id,)+
        }

        /// All built-in ex actions in canonical command order.
        pub static ACTION_CATALOG: &[ActionDefinition] = &[
            $(ActionDefinition {
                id: ActionId::$id,
                command: $command,
                aliases: &[$($alias),*],
                label: $label,
                description: $description,
                category: ActionCategory::$category,
                arguments: $arguments,
                default_shortcuts: &[$($shortcut),*],
                route: $route,
                native_requirement: NativeRequirement::$requirement,
            },)+
        ];
    };
}

impl ActionId {
    /// Obtain the one catalog definition for this identity.
    #[must_use]
    pub const fn definition(self) -> &'static ActionDefinition {
        &ACTION_CATALOG[self as usize]
    }
}

/// Find an action by canonical command or alias, with an optional leading colon.
#[must_use]
pub fn find_action(command: &str) -> Option<&'static ActionDefinition> {
    let command = command.strip_prefix(':').unwrap_or(command);
    ACTION_CATALOG
        .iter()
        .find(|action| action.command == command || action.aliases.contains(&command))
}

use ActionArgumentKind::{Choice, Meter, Number, Path, Text, Unsigned};
use ActionArguments::{Expression, NativeSyntax, None as NoArguments, Positional};
use ActionRoute::{Native, Presentation, Transport};

action_catalog! {
    AudioProfile => "audio-profile", ["aprofile"], "Audio profile", "Inspect or select the explicit audio device profile.",
        Audio, NativeSyntax("[status|list|reopen|PATH]"), None, Native, [];
    Automation => "automation", ["autos"], "Automation", "List scheduled automation points.",
        Mixer, NoArguments, None, Native, [];
    Autoreparse => "autoreparse", ["auto-parse"], "Automatic reparse", "Inspect or change source reparse debounce.",
        Document, NativeSyntax("[on [MILLISECONDS]|off]"), None, Native, [];
    Bpm => "bpm", [], "Set tempo", "Set the transport tempo in beats per minute.",
        Transport, Positional(&[argument("BPM", Number)]), None, Native, [];
    Checkpoint => "checkpoint", [], "Checkpoint source", "Retain the current draft in source history.",
        Document, Positional(&[optional("LABEL", Text)]), None, Native, [];
    Click => "click", [], "Click track", "Enable the metronome or change its level, frequency, or accent.",
        Transport, NativeSyntax("on|off|vol DB|freq HZ|accent HZ|accent-on BEAT"), None, Native, [];
    Constraints => "constraints", [], "Constraints", "Show the schedule's constraints.",
        Inspection, NoArguments, None, Native, [];
    CountIn => "count-in", [], "Arm count-in", "Arm a count-in before the next play.",
        Transport, Positional(&[argument("BARS", Unsigned)]), None, Native, ["M-c", ":count-in"];
    Cue => "cue", [], "Fire cue", "Trigger the named cue.",
        Transport, Positional(&[argument("NAME", Text)]), None, Native, [];
    Cues => "cues", [], "Cues", "Show available cues.",
        Transport, NoArguments, None, Native, [];
    Denote => "denote", [], "Denote structure", "Inspect or write the program's denoted schema.",
        Inspection, NativeSyntax("[--out PATH]"), None, Native, [];
    Errors => "errors", ["diag"], "Diagnostics pane", "Toggle source diagnostics.",
        Workbench, NoArguments, None, Presentation, ["F3"];
    Eval => "eval", [], "Evaluate expression", "Evaluate Neume source in the persistent editor session.",
        Document, Expression, None, Native, [];
    Export => "export", [], "Export score", "Write the scheduled arrangement or a selected voice.",
        Export, NativeSyntax("midi|lilypond|musicxml|rpp PATH [--voice NAME] [--bpm N] [--ppq N] [--title TEXT]"), Schedule, Native, [];
    FastForward => "ff", ["fast-forward", "forward"], "Fast forward", "Move forward by the given number of bars.",
        Transport, Positional(&[argument("BARS", Unsigned)]), None, Native, [];
    Genres => "genres", [], "Browse genres", "Inspect, compare, or compose registered genres and activations.",
        Inspection, NativeSyntax("[list [FILTER]|show NAME|tree NAME|path A B|compose A B [NAME...]|punctuations|role-schemes]"), None, Native, [];
    Goto => "goto", [], "Go to source location", "Move the editor timeline or cursor to a bar or voice.",
        Workbench, NativeSyntax("BAR|VOICE"), None, Presentation, [];
    Group => "group", [], "Edit mixer group", "Create or remove a group or change its mix state.",
        Mixer, NativeSyntax("new NAME MEMBERS [submix]|vol NAME DB|pan NAME VALUE|mute NAME|solo NAME|rm NAME"), None, Native, [];
    Groups => "groups", [], "Mixer groups", "List mixer groups and their membership.",
        Mixer, NoArguments, None, Native, [];
    Gui => "gui", [], "Plugin window", "Open, close, or toggle a track's native plugin window.",
        Instrument, Positional(&[argument("ACTION", Choice(&["open", "close", "toggle"])), argument("TRACK", Text)]), None, Native, [];
    Help => "help", ["h"], "Help", "Toggle the shortcut help overlay.",
        Workbench, NoArguments, None, Presentation, ["F1"];
    History => "history", [], "Command history", "Inspect the runtime undo log.",
        Document, NoArguments, None, Native, [];
    Language => "language", ["lang", "view"], "Language view", "Open the semantic language view picker.",
        Workbench, NoArguments, None, Presentation, ["M-S-v"];
    Launch => "launch", [], "Launch scene", "Launch a scene or one track in that scene.",
        Transport, Positional(&[argument("SCENE", Text), optional("TRACK", Text)]), None, Native, [];
    LoadProject => "load-project", [], "Load project", "Open a project and layer its runtime state onto the composition.",
        Project, Positional(&[argument("PATH", Path)]), None, Native, [];
    LoadSnapshot => "load-snapshot", [], "Load snapshot", "Restore live state from a snapshot file.",
        Project, Positional(&[argument("PATH", Path)]), Runtime, Native, [];
    Macros => "macros", [], "Macro controls", "List the source's named macros and controls.",
        Mixer, NoArguments, None, Native, [];
    Meta => "meta", [], "Program metadata", "Show the composition's metadata.",
        Inspection, NoArguments, None, Native, [];
    Meter => "meter", [], "Set meter", "Set the transport time signature.",
        Transport, Positional(&[argument("N/M", Meter)]), None, Native, [];
    MidiActivity => "midi-activity", [], "MIDI input activity", "Show recent MIDI input activity.",
        Midi, NoArguments, None, Native, [];
    MidiClock => "midi-clock", ["mck"], "MIDI clock", "Inspect or change the source's MIDI clock binding.",
        Midi, NativeSyntax("[master on PORT|slave on PORT|off]"), None, Native, [];
    MidiInput => "midi-input", ["midi-in"], "MIDI input", "List input ports or open a named input.",
        Midi, NativeSyntax("list|open PORT"), None, Native, [];
    MidiRoute => "midi-route", [], "MIDI route", "Declare a route from a MIDI source to its target.",
        Midi, NativeSyntax("SOURCE [FILTER] -> TARGET"), None, Native, [];
    Mods => "mods", ["modulations"], "Modulators", "List modulation plans.",
        Mixer, NoArguments, None, Native, [];
    Monitor => "monitor", ["midi-monitor"], "MIDI and plugin monitor", "Show or filter the live event monitor.",
        Workbench, NativeSyntax("[clear|pause|filter TEXT]"), None, Presentation, [];
    Mute => "mute", [], "Track mute", "Toggle the selected track's mute state.",
        Mixer, Positional(&[argument("TRACK", Text)]), None, Native, [];
    Olog => "olog", [], "Structural queries", "Inspect architecture, realization, and provenance relationships.",
        Inspection, NativeSyntax("[concepts|path QUERY|path FROM TO|realizes RESULT SOURCE|introduced-by RESULT CONCRETE|competing-analyses OVERLAY...|doubling REQUEST RESULT SOURCE|package RESULT OPERATION]"), None, Native, [];
    Open => "open", ["e"], "Open source", "Open a source file after saving any draft edits.",
        Document, Positional(&[argument("PATH", Path)]), CleanSource, Native, [];
    OpenForce => "open!", ["e!"], "Open and discard draft", "Discard draft edits and open a source file.",
        Document, Positional(&[argument("PATH", Path)]), None, Native, [];
    Pan => "pan", [], "Track pan", "Set the selected track's stereo pan.",
        Mixer, Positional(&[argument("TRACK", Text), argument("PAN", Number)]), None, Native, [];
    Panic => "panic", [], "MIDI panic", "Cut all notes and keep the transport running.",
        Transport, NoArguments, None, Native, ["M-k", ":panic"];
    Parse => "parse", [], "Reparse source", "Reparse and reschedule with source diagnostics.",
        Document, NoArguments, None, Native, ["M-r", ":parse"];
    Play => "play", [], "Play", "Start the transport.",
        Transport, NoArguments, None, Transport(TransportAction::Play), [];
    PluginList => "plugin-list", [], "Plugin parameters", "List the parameters of a track's native plugin.",
        Instrument, Positional(&[optional("TRACK", Text)]), None, Native, [];
    PluginMap => "plugin-map", [], "Map plugin parameter", "Bind a live expression to a plugin parameter.",
        Instrument, NativeSyntax("TRACK PARAM EXPR"), Runtime, Native, [];
    PluginMidiMap => "plugin-midi-map", [], "Inspect plugin MIDI mapping", "Show the track's reported plugin MIDI mappings.",
        Instrument, Positional(&[optional("TRACK", Text)]), None, Native, [];
    PluginParam => "plugin-param", [], "Set plugin parameter", "Write a value to a live plugin parameter.",
        Instrument, Positional(&[argument("TRACK", Text), argument("PARAM", Text), argument("VALUE", Number)]), Runtime, Native, [];
    PluginUnmap => "plugin-unmap", [], "Unmap plugin parameter", "Remove a plugin parameter's expression mapping.",
        Instrument, Positional(&[argument("TRACK", Text), argument("PARAM", Text)]), Runtime, Native, [];
    Quantize => "quantize", [], "Launch quantization", "Set the boundary used when launching clips.",
        Transport, Positional(&[argument("QUANTIZE", Choice(&["none", "1/16", "1/4", "1/2", "1"]))]), None, Native, [];
    Quit => "quit", ["q"], "Quit", "Exit the terminal after saving any draft edits.",
        Workbench, NoArguments, CleanSource, Presentation, [];
    QuitForce => "quit!", ["q!"], "Quit and discard draft", "Discard draft edits and exit the terminal.",
        Workbench, NoArguments, None, Presentation, [];
    Rec => "rec", [], "Record audio", "Arm or finish a track's input recording.",
        Audio, Positional(&[argument("ACTION", Choice(&["arm", "disarm"])), argument("TRACK", Text)]), None, Native, [];
    Recipes => "recipes", [], "Browse recipes", "List recipes or inspect a named recipe on an axis.",
        Inspection, NativeSyntax("[-a AXIS] [NAME]"), None, Native, [];
    Redo => "redo", [], "Redo live command", "Redo the next runtime command from history.",
        Document, NoArguments, None, Native, [];
    Rewind => "rewind", ["rew", "re"], "Rewind", "Return to the start or step backward by a number of bars.",
        Transport, Positional(&[optional("BARS", Unsigned)]), None, Native, [];
    Run => "run", [], "Switch workbench mode", "Toggle composition and improv mode.",
        Workbench, NoArguments, None, Presentation, ["F2"];
    Save => "save", ["w"], "Save source", "Save the source draft to the bound or supplied path.",
        Document, Positional(&[optional("PATH", Path)]), None, Native, ["M-s", ":w"];
    SaveProject => "save-project", [], "Save project", "Capture the current runtime state in a project file.",
        Project, Positional(&[optional("PATH", Path)]), Runtime, Native, [];
    SaveSnapshot => "save-snapshot", [], "Save snapshot", "Write a live snapshot to a path.",
        Project, Positional(&[argument("PATH", Path)]), Runtime, Native, [];
    Schedule => "schedule", [], "Inspect schedule", "Show a schedule summary or a voice's event count.",
        Inspection, NativeSyntax("[--voice NAME]"), Schedule, Native, [];
    Scope => "scope", [], "Waveform scope", "Show a waveform tap or change its window, scale, or trigger.",
        Workbench, NativeSyntax("[TRACK|master|window|scale|trigger]"), None, Presentation, [];
    Seek => "seek", [], "Seek to bar", "Move playback and the timeline cursor to a bar.",
        Transport, Positional(&[argument("BAR", Unsigned)]), None, Native, [];
    Send => "send", [], "Set send level", "Change the level of an existing track send.",
        Mixer, NativeSyntax("TRACK SEND_INDEX (DB|off|-inf)"), None, Native, [];
    SendAdd => "send-add", [], "Add send", "Add a route from a track to a send target.",
        Mixer, Positional(&[argument("TRACK", Text), argument("TARGET", Text), argument("DB", Number), optional("MODE", Choice(&["pre", "post"]))]), None, Native, [];
    SendEnable => "send-enable", [], "Enable send", "Enable or bypass a track send.",
        Mixer, Positional(&[argument("TRACK", Text), argument("SEND_INDEX", Unsigned), argument("STATE", Choice(&["on", "off"]))]), None, Native, [];
    SendMode => "send-mode", [], "Set send tap", "Select a pre-fader or post-fader send tap.",
        Mixer, Positional(&[argument("TRACK", Text), argument("SEND_INDEX", Unsigned), argument("MODE", Choice(&["pre", "post"]))]), None, Native, [];
    SendRemove => "send-remove", [], "Remove send", "Remove a send from a track by index.",
        Mixer, Positional(&[argument("TRACK", Text), argument("SEND_INDEX", Unsigned)]), None, Native, [];
    Sends => "sends", [], "Track sends", "List tracks with sends and their targets.",
        Mixer, NoArguments, None, Native, [];
    Solo => "solo", [], "Track solo", "Toggle the selected track's solo state.",
        Mixer, Positional(&[argument("TRACK", Text)]), None, Native, [];
    Stop => "stop", [], "Stop", "Stop the transport.",
        Transport, NoArguments, None, Transport(TransportAction::Stop), [];
    StopTrack => "stop-track", [], "Stop track", "Stop clip playback on a selected track.",
        Transport, Positional(&[argument("TRACK", Text)]), None, Native, [];
    SwapPolicy => "swap-policy", ["swap"], "Live edit swap policy", "Inspect or change the sparse edit transition policy.",
        Document, NativeSyntax("[session|cut|boundary QUANTIZE|crossfade TICKS]"), None, Native, [];
    SynthProgram => "synth-program", ["prog"], "Set synth program", "Select a built-in synth preset for a track.",
        Instrument, Positional(&[argument("TRACK", Text), argument("PRESET", Text)]), None, Native, [];
    Tap => "tap", [], "Tap tempo", "Record a tap to estimate the transport tempo.",
        Transport, NoArguments, None, Native, [];
    Theory => "theory", [], "Theory model", "Summarize the theory model on an axis.",
        Inspection, Positional(&[optional("AXIS", Text)]), None, Native, [];
    TheoryOverrides => "theory-overrides", ["overrides"], "Scoped theory overrides", "Inspect the source's section theory overrides.",
        Inspection, NoArguments, None, Native, [];
    Tracks => "tracks", [], "Tracks", "List session tracks.",
        Transport, NoArguments, None, Native, [];
    Tutorial => "tutorial", [], "Tutorial", "Open the terminal's interactive tutorial.",
        Workbench, NoArguments, None, Presentation, [];
    Undo => "undo", [], "Undo live command", "Undo the latest undoable runtime command.",
        Document, NoArguments, None, Native, [];
    UndoBuffer => "undo-buffer", ["buffer-undo"], "Undo source edit", "Restore the previous source checkpoint.",
        Document, NoArguments, None, Native, [];
    UndoList => "undo-list", ["edit-log"], "Live undo list", "Toggle the runtime undo history view.",
        Workbench, NoArguments, None, Presentation, [];
    Vol => "vol", [], "Track volume", "Set the selected track's volume in decibels.",
        Mixer, Positional(&[argument("TRACK", Text), argument("DB", Number)]), None, Native, [];
    Watch => "watch", [], "Watch source file", "Inspect or control external source-file watching.",
        Document, Positional(&[optional("STATE", Choice(&["on", "off"]))]), None, Native, [];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_preserve_argument_and_effect_identity() {
        let open = ActionId::Open.definition();
        assert_eq!(find_action(":e"), Some(open));
        assert_eq!(open.arguments.hint().as_deref(), Some("PATH"));
        assert_eq!(
            ActionId::SendAdd.definition().arguments.hint().as_deref(),
            Some("TRACK TARGET DB [pre|post]")
        );
        assert_eq!(
            ActionId::Eval.definition().arguments,
            ActionArguments::Expression
        );
        assert_eq!(ActionId::Play.definition().arguments.hint(), None);
        assert_eq!(find_action(":e!"), Some(ActionId::OpenForce.definition()));
    }

    #[test]
    fn known_disabled_states_preserve_forced_and_surface_specific_actions() {
        let context = ActionContext {
            source_modified: true,
            ..ActionContext::default()
        };
        let terminal = |action: ActionId| {
            action
                .definition()
                .availability(ActionSurface::Terminal, context)
        };
        assert_eq!(
            terminal(ActionId::Open),
            ActionAvailability::Disabled(ActionReason::UnsavedSource)
        );
        assert_eq!(terminal(ActionId::OpenForce), ActionAvailability::Enabled);
        assert_eq!(
            terminal(ActionId::Schedule),
            ActionAvailability::Disabled(ActionReason::NoSchedule)
        );
        assert_eq!(
            terminal(ActionId::PluginParam),
            ActionAvailability::Disabled(ActionReason::NoRuntime)
        );
        assert_eq!(
            ActionId::Save
                .definition()
                .availability(ActionSurface::Application, context),
            ActionAvailability::Unavailable(ActionReason::NoApplicationRoute)
        );
        assert_eq!(
            ActionId::Help
                .definition()
                .availability(ActionSurface::Application, context),
            ActionAvailability::Unavailable(ActionReason::TerminalPresentation)
        );
    }
}
