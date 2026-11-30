//! `neume export` subcommand.
//!
//! Loads either a `.neu` source (schedules it to one or more
//! patterns) or a JSON-shaped [`neume_core::Pattern<MidiEvent>`] and writes the
//! result as MIDI, MPE MIDI, LilyPond, MusicXML, or a Reaper project file.

use std::io::Read;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use neume_core::{MidiEvent, Pattern};
use neume_output::{
    ExportReport, ExportSupportStatus, ExportTarget, TargetDiagnosticDescriptor, VoiceLimit,
};

use crate::CliError;

/// Output format for `neume export`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Standard MIDI File, Type 0 or multi-voice Type 1.
    Midi,
    /// Microtonal per-note-expression Standard MIDI File.
    Mpe,
    /// LilyPond `.ly` source.
    Lilypond,
    /// MusicXML 4.0 partwise document.
    Musicxml,
    /// Reaper project file.
    Rpp,
}

const LILYPOND_SINGLE_VOICE_LIMIT: TargetDiagnosticDescriptor = TargetDiagnosticDescriptor::new(
    "neume_cli::export::lilypond",
    "lilypond.cli.single_voice_limit",
    "CLI Lilypond export accepts one selected voice because its pattern adapter emits one expression block",
);

const LILYPOND_PERFORMANCE_CONTEXT_NOT_EMITTED: TargetDiagnosticDescriptor =
    TargetDiagnosticDescriptor::new(
        "neume_cli::export::lilypond",
        "lilypond.cli.performance_context_not_emitted",
        "CLI Lilypond export does not encode tempo, meter, metadata, bus identity, sends, or effects",
    );

const LILYPOND_REPORT_DIAGNOSTICS: &[TargetDiagnosticDescriptor] = &[
    LILYPOND_SINGLE_VOICE_LIMIT,
    LILYPOND_PERFORMANCE_CONTEXT_NOT_EMITTED,
];

/// `neume export` arguments.
#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Input file: either `.neu` source or a JSON-shaped Pattern<MidiEvent>.
    /// Use `-` for stdin (forces JSON input).
    #[arg(short = 'i', long = "input")]
    pub input: String,
    /// Destination file path.
    #[arg(short = 'o', long = "output")]
    pub output: PathBuf,
    /// Output format.
    #[arg(short = 'f', long = "format", value_enum)]
    pub format: Format,
    /// Tempo in BPM. Overrides any `@bpm` directive in `.neu` input.
    #[arg(long = "bpm")]
    pub bpm: Option<f64>,
    /// Pulses per quarter. Overrides any `@ppq` directive in `.neu` input.
    #[arg(long = "ppq")]
    pub ppq: Option<u32>,
    /// Track or staff name; for `.neu` input, selects one voice to export.
    /// Multi-voice Lilypond export requires a selection.
    #[arg(long = "track-name", default_value = "")]
    pub track_name: String,
    /// Commit the parsed program, render trace, and artifact digest to this
    /// panproto history directory. Available for `.neu` inputs.
    #[arg(long = "provenance")]
    pub provenance: Option<PathBuf>,
}

/// File metadata (`@title`/`@composer`/`@album`) plus the program's
/// `@meter` and tempo timeline, forwarded from a `.neu` schedule into
/// the export writers. Empty (and 4/4) for JSON input, which carries no
/// directives.
#[derive(Clone, Debug)]
struct ExportMeta {
    title: String,
    composer: String,
    album: String,
    meter: neume_core::ticks::Meter,
    cycle: Option<neume_core::CycleForm>,
    /// Authoritative grouped-cycle length, scaled to the output PPQ.
    bar_ticks: neume_core::ticks::Ticks,
    /// Sampled tempo staircase for the MIDI conductor track. Empty when
    /// the program declares no tempo automation (a single constant BPM
    /// then rides the `bpm` argument, honouring any `--bpm` override).
    tempo: Vec<neume_output::TempoChange>,
    /// Continuous-controller streams for the exported voice: the voice's
    /// own `automate` plan plus every global `mod name = lfo ...` LFO,
    /// sampled across the arrangement. Empty for JSON input and for a
    /// program that declares no automation or modulation.
    controls: Vec<neume_output::ControlPattern>,
    /// Ornament pitch-bend stream for the selected voice.
    bends: Pattern<neume_core::PitchBendEvent>,
    /// Named tuning used to interpret scheduled MIDI keys as degrees.
    tuning: Option<String>,
}

impl Default for ExportMeta {
    fn default() -> Self {
        Self {
            title: String::new(),
            composer: String::new(),
            album: String::new(),
            meter: neume_core::ticks::Meter::standard(),
            cycle: None,
            bar_ticks: neume_core::ticks::BAR,
            tempo: Vec::new(),
            controls: Vec::new(),
            bends: Pattern::from_events([], "pitch bends"),
            tuning: None,
        }
    }
}

/// Build the CC control streams the MIDI exporter merges into the
/// exported voice's track: the voice's own `automate` plan (if any) plus
/// every global `mod name = lfo ...` modulation, sampled across
/// `span_ticks`. The automation stream fires on the voice's resolved
/// channel (read off its note events, defaulting to channel 0 for a
/// pure-`automate` voice whose note pattern is empty); each modulation
/// stream fires on its own configured channel. Modulation values come
/// from [`neume_dsl::ModulationPlan::sample_cc`], the same sampler the
/// live runtime uses, so an exported file and a live take agree.
fn build_controls(
    sched: &neume_dsl::Schedule,
    voice_name: &str,
    pattern: &Pattern<MidiEvent>,
    bpm: f64,
    ppq: u32,
    span_ticks: neume_core::ticks::Ticks,
) -> Vec<neume_output::ControlPattern> {
    use neume_output::{ControlEvent, ControlPattern};

    let mut controls: Vec<ControlPattern> = Vec::new();

    if let Some(plan) = sched.automations.get(voice_name) {
        let channel = pattern.events().first().map_or(0, MidiEvent::channel);
        let events = plan
            .points
            .iter()
            .map(|(tick, value)| ControlEvent {
                start_tick: *tick,
                cc_number: plan.cc,
                value: *value,
                channel,
            })
            .collect();
        controls.push(ControlPattern::new(
            format!("{voice_name} automation"),
            events,
        ));
    }

    if span_ticks > 0 && !sched.modulations.is_empty() {
        // One sample every 1/24 quarter keeps the LFO smooth without
        // flooding the track; `bpm`/`ppq` convert each tick to the
        // absolute seconds the live sampler keys on.
        let step = neume_core::ticks::Ticks::from((ppq / 24).max(1));
        let seconds_per_tick = 60.0 / (bpm * f64::from(ppq.max(1)));
        for (name, plan) in &sched.modulations {
            let mut events: Vec<ControlEvent> = Vec::new();
            let mut t: neume_core::ticks::Ticks = 0;
            while t < span_ticks {
                events.push(ControlEvent {
                    start_tick: t,
                    cc_number: plan.cc,
                    value: plan.sample_cc(t as f64 * seconds_per_tick),
                    channel: plan.channel,
                });
                t += step;
            }
            controls.push(ControlPattern::new(format!("mod {name}"), events));
        }
    }

    controls
}

/// Flatten a schedule's tempo timeline into a chronological staircase
/// of [`neume_output::TempoChange`]s. Each schedule point contributes a
/// change at its tick; a point carrying a ramp additionally samples one
/// change per beat across the ramp span so the ramp renders as a
/// staircase of `Tempo` metas. The per-beat BPM is read from a
/// [`neume_engine::tempo_map::TempoMap`] built from the same timeline, so
/// the offline metas trace the exact curve the live runtime plays.
fn flatten_tempo(sched: &neume_dsl::Schedule) -> Vec<neume_output::TempoChange> {
    use neume_core::Ease;
    use neume_engine::tempo_map::{RampSegment, TempoMap, TempoPoint};

    fn curve_from_token(token: &str) -> Ease {
        match token {
            "hold" | "step" => Ease::Hold,
            "ease-in" => Ease::EaseIn,
            "ease-out" => Ease::EaseOut,
            "ease-in-out" => Ease::EaseInOut,
            _ => Ease::Linear,
        }
    }

    let rt_points: Vec<TempoPoint> = sched
        .tempo
        .iter()
        .map(|p| TempoPoint {
            tick: p.at_tick,
            bpm: p.bpm,
            ramp: p.ramp.as_ref().map(|r| RampSegment {
                target_tick: r.target_tick,
                target_bpm: r.target_bpm,
                curve: curve_from_token(&r.curve),
            }),
        })
        .collect();
    let map = TempoMap::new(sched.ppq, rt_points);

    let beat = neume_core::ticks::Ticks::from(sched.ppq.max(1));
    let mut changes: Vec<neume_output::TempoChange> = Vec::new();
    for p in &sched.tempo {
        changes.push(neume_output::TempoChange {
            tick: p.at_tick,
            bpm: p.bpm,
        });
        if let Some(r) = &p.ramp {
            let mut t = p.at_tick + beat;
            // The ramp's target tick is anchored by the following
            // schedule point, so sample only the open interior here.
            while t < r.target_tick {
                changes.push(neume_output::TempoChange {
                    tick: t,
                    bpm: map.bpm_at(t),
                });
                t += beat;
            }
        }
    }
    changes
}

fn read_input(input: &str) -> Result<String, CliError> {
    if input == "-" {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else {
        Ok(std::fs::read_to_string(input)?)
    }
}

fn mpe_channel_pool() -> neume_rt::ChannelPool {
    // Zero-based channel 0 is the lower-zone manager. In MPE, all remaining
    // channels are zone members; channel 9 has no intrinsic drum role.
    neume_rt::ChannelPool::new(1..16)
}

/// Run the export subcommand and print one JSON export report to stdout.
pub fn run(args: &ExportArgs) -> Result<(), CliError> {
    let source = read_input(&args.input)?;
    let path = if args.input == "-" {
        None
    } else {
        Some(Path::new(&args.input))
    };
    let is_neu = path.is_some_and(|p| p.extension().is_some_and(|e| e == "neu"));

    if is_neu {
        return run_neu(&source, args);
    }
    if args.provenance.is_some() {
        return Err(CliError::Usage(
            "--provenance requires a `.neu` input file".to_owned(),
        ));
    }

    let pattern: Pattern<MidiEvent> = serde_json::from_str(&source)?;
    let bpm = args.bpm.unwrap_or(120.0);
    let ppq = args.ppq.unwrap_or(480);
    let track_name = if args.track_name.is_empty() {
        String::new()
    } else {
        args.track_name.clone()
    };
    let voice_name = if !track_name.is_empty() {
        track_name.clone()
    } else if !pattern.name.is_empty() {
        pattern.name.clone()
    } else {
        "pattern".to_owned()
    };
    let report = build_export_report(args.format, vec![voice_name])?;
    emit(
        &pattern,
        args,
        bpm,
        ppq,
        &track_name,
        None,
        &ExportMeta::default(),
    )?;
    print_export_report(&report)
}

/// Export a `.neu` source. With no `--track-name` and more than one
/// voice the whole arrangement is written at once (one MIDI track,
/// MusicXML part, or RPP track per voice); otherwise a single voice is
/// selected and exported.
fn run_neu(source: &str, args: &ExportArgs) -> Result<(), CliError> {
    use neume_dsl::lifecycle::HookPhase;

    let (program, traced) = build_schedule(source, args)?;
    let sched = traced.schedule;
    let bpm = args.bpm.unwrap_or(sched.bpm);
    let ppq = args.ppq.unwrap_or(sched.ppq);
    let voice_count = sched.voices.len();
    if voice_count == 0 {
        return Err(CliError::NoVoices);
    }
    let stage_hooks = || {
        crate::source::stage_hooks(
            &program,
            source,
            &args.input,
            &[HookPhase::Compile, HookPhase::Export],
        )
    };
    let (report, hooks) = if args.track_name.is_empty() && voice_count > 1 {
        let requested = sched.voices.keys().cloned().collect::<Vec<_>>();
        let report = build_export_report(args.format, requested.clone())?;
        if report.support_status == ExportSupportStatus::Unsupported {
            print_export_report(&report)?;
            return Err(CliError::AmbiguousVoice {
                available: requested,
            });
        }
        let hooks = stage_hooks()?;
        emit_multi(&sched, args, bpm, ppq)?;
        (report, hooks)
    } else {
        let (pattern, track_name, min_end_tick, meta) = load_single(&sched, args, bpm, ppq)?;
        let report = build_export_report(args.format, vec![track_name.clone()])?;
        let hooks = stage_hooks()?;
        emit(&pattern, args, bpm, ppq, &track_name, min_end_tick, &meta)?;
        (report, hooks)
    };
    if let Some(directory) = &args.provenance {
        commit_provenance(source, args, bpm, ppq, &traced.trace, directory)?;
    }
    print_export_report(&report)?;
    crate::source::emit_hooks(hooks);
    Ok(())
}

fn build_export_report(format: Format, requested: Vec<String>) -> Result<ExportReport, CliError> {
    let (target, diagnostics, limit) = match format {
        Format::Midi => (
            ExportTarget::Midi,
            neume_output::midi::MIDI_REPORT_DIAGNOSTICS,
            None,
        ),
        Format::Mpe => (
            ExportTarget::Mpe,
            neume_output::mpe::MPE_REPORT_DIAGNOSTICS,
            None,
        ),
        Format::Lilypond => (
            ExportTarget::Lilypond,
            LILYPOND_REPORT_DIAGNOSTICS,
            Some(VoiceLimit::new(1, LILYPOND_SINGLE_VOICE_LIMIT)),
        ),
        Format::Musicxml => (
            ExportTarget::MusicXml,
            neume_output::musicxml::MUSICXML_REPORT_DIAGNOSTICS,
            None,
        ),
        Format::Rpp => (
            ExportTarget::ReaperRpp,
            neume_output::rpp::RPP_REPORT_DIAGNOSTICS,
            None,
        ),
    };
    let result = if limit
        .as_ref()
        .is_some_and(|voice_limit| requested.len() > voice_limit.maximum_voices)
    {
        ExportReport::unsupported(
            target,
            requested,
            Vec::new(),
            limit,
            diagnostics.iter().copied(),
        )
    } else {
        ExportReport::supported(
            target,
            requested.clone(),
            requested,
            limit,
            diagnostics.iter().copied(),
        )
    };
    result.map_err(|error| CliError::Output(format!("export report: {error}")))
}

fn print_export_report(report: &ExportReport) -> Result<(), CliError> {
    println!("{}", serde_json::to_string(report)?);
    Ok(())
}

fn commit_provenance(
    source: &str,
    args: &ExportArgs,
    bpm: f64,
    ppq: u32,
    render_trace: &neume_dsl::RenderTrace,
    directory: &Path,
) -> Result<(), CliError> {
    use neume_history::derivation::{
        ArtifactDigest, BridgeRecord, Derivation, SchemaColimitRecord, Trace, TraceInput,
        TransformApplication,
    };

    let program = neume_foreign::Registry::global()
        .parse(
            neume_foreign::Language::Neume,
            source.as_bytes(),
            &args.input,
        )
        .map_err(|error| CliError::Output(format!("provenance parse: {error}")))?;
    let artifact = ArtifactDigest::from_file(&args.output, format_name(args.format))
        .map_err(|error| CliError::Output(error.to_string()))?;
    let mut versions = std::collections::BTreeMap::new();
    for crate_name in ["neume-cli", "neume-foreign", "neume-output"] {
        versions.insert(crate_name.to_owned(), env!("CARGO_PKG_VERSION").to_owned());
    }
    let trace = Trace::from_input(
        bpm,
        ppq,
        TraceInput {
            transform_applications: render_trace
                .transform_applications
                .iter()
                .map(|application| TransformApplication {
                    voice: application.voice.clone(),
                    transform: application.transform.clone(),
                    args: application.args.clone(),
                    seed: application.seed,
                })
                .collect(),
            schema_colimits: render_trace
                .schema_colimits
                .iter()
                .map(|colimit| SchemaColimitRecord {
                    inputs: colimit.inputs.clone(),
                    policy: colimit.policy.clone(),
                })
                .collect(),
            bridge_invocations: vec![BridgeRecord {
                language: "neume".to_owned(),
                source_path: args.input.clone(),
            }],
            crate_versions: versions,
        },
    );
    let derivation = Derivation {
        program,
        trace,
        artifacts: vec![artifact],
    };
    let mut history = if directory.join(".panproto").is_dir() {
        neume_history::History::open(directory)
    } else {
        neume_history::History::init(directory)
    }
    .map_err(|error| CliError::Output(format!("provenance history: {error}")))?;
    history
        .commit_derivation(&derivation, "render artifact", "neume-cli")
        .map_err(|error| CliError::Output(format!("provenance commit: {error}")))?;
    Ok(())
}

const fn format_name(format: Format) -> &'static str {
    match format {
        Format::Midi => "midi",
        Format::Mpe => "mpe",
        Format::Lilypond => "lilypond",
        Format::Musicxml => "musicxml",
        Format::Rpp => "rpp",
    }
}

/// Parse, resolve imports for, and schedule a `.neu` source.
fn build_schedule(
    source: &str,
    args: &ExportArgs,
) -> Result<(neume_dsl::Program, neume_dsl::TracedSchedule), CliError> {
    let prog = crate::source::parse_source(source, &args.input)?;
    // This runs only for a real `.neu` file (stdin JSON takes the other
    // branch), so `import` statements resolve against the file's parent
    // directory before scheduling.
    let base = Path::new(&args.input)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let prog = crate::source::resolve_program(&prog, &base)?;
    let traced = crate::source::render_schedule_traced(&prog, source, &args.input)?;
    Ok((prog, traced))
}

/// Select and materialise a single voice from `sched`. With an empty
/// `--track-name` the caller guarantees exactly one voice, which is
/// chosen automatically; otherwise the named voice is selected (and a
/// missing name yields [`CliError::UnknownVoice`]).
fn load_single(
    sched: &neume_dsl::Schedule,
    args: &ExportArgs,
    bpm: f64,
    ppq: u32,
) -> Result<
    (
        Pattern<MidiEvent>,
        String,
        Option<neume_core::ticks::Ticks>,
        ExportMeta,
    ),
    CliError,
> {
    let chosen: &str = if args.track_name.is_empty() {
        sched
            .voices
            .keys()
            .next()
            .map(String::as_str)
            .ok_or(CliError::NoVoices)?
    } else {
        args.track_name.as_str()
    };
    let pattern = sched
        .voices
        .get(chosen)
        .cloned()
        .ok_or_else(|| CliError::UnknownVoice {
            name: chosen.to_owned(),
        })?;
    let total = arrangement_total_ticks(sched, ppq);
    let end_tick = if total > 0 { Some(total) } else { None };
    // Engage the tempo staircase only when the program declares real
    // automation (more than the seed point). A single constant tempo
    // rides the `bpm` argument instead, which keeps `--bpm` overrides
    // and every single-tempo golden byte-for-byte unchanged.
    let tempo = if sched.tempo.len() > 1 {
        flatten_tempo(sched)
    } else {
        Vec::new()
    };
    // Sample CC streams across the arrangement; a program with no
    // section ranges falls back to the exported voice's own span so a
    // standalone `mod`/`automate` still writes controllers.
    let span = if total > 0 {
        total
    } else {
        pattern.duration_ticks()
    };
    let controls = build_controls(sched, chosen, &pattern, bpm, ppq, span);
    let bends = sched
        .pitch_bends
        .get(chosen)
        .cloned()
        .unwrap_or_else(|| Pattern::from_events([], format!("{chosen}:bends")));
    let meta = ExportMeta {
        title: sched.title.clone(),
        composer: sched.composer.clone(),
        album: sched.album.clone(),
        meter: neume_dsl::schedule_meter(sched.meter),
        cycle: Some(scaled_cycle(sched, ppq)),
        bar_ticks: scaled_cycle_ticks(sched, ppq),
        tempo,
        controls,
        bends,
        tuning: sched.tuning.clone(),
    };
    Ok((pattern, chosen.to_owned(), end_tick, meta))
}

/// Export every voice of `sched` in one invocation: a Type 1 SMF with
/// one track per voice, a MusicXML document with one part per voice, or
/// an RPP project with one track per voice. LilyPond has no multi-part
/// writer, so a multi-voice `.neu` without `--track-name` still requires
/// a voice selection for that format.
fn emit_multi(
    sched: &neume_dsl::Schedule,
    args: &ExportArgs,
    bpm: f64,
    ppq: u32,
) -> Result<(), CliError> {
    let meter = neume_dsl::schedule_meter(sched.meter);
    let total = arrangement_total_ticks(sched, ppq);
    let min_end_tick = if total > 0 { Some(total) } else { None };
    let voices: Vec<(&str, &Pattern<MidiEvent>)> =
        sched.voices.iter().map(|(k, v)| (k.as_str(), v)).collect();
    let project_title = if sched.title.is_empty() {
        "neume"
    } else {
        sched.title.as_str()
    };
    let output_cycle = scaled_cycle(sched, ppq);
    match args.format {
        Format::Midi => {
            let tempo = if sched.tempo.len() > 1 {
                flatten_tempo(sched)
            } else {
                Vec::new()
            };
            // One CC bundle per voice: its own `automate` plan plus every
            // global modulation, sampled across the arrangement (or the
            // voice's own span when the program has no section ranges).
            let controls_owned: Vec<Vec<neume_output::ControlPattern>> = voices
                .iter()
                .map(|(name, pat)| {
                    let span = if total > 0 {
                        total
                    } else {
                        pat.duration_ticks()
                    };
                    build_controls(sched, name, pat, bpm, ppq, span)
                })
                .collect();
            let controls_per_voice: Vec<&[neume_output::ControlPattern]> =
                controls_owned.iter().map(Vec::as_slice).collect();
            let midi_meta = neume_output::MidiMetadata {
                title: sched.title.as_str(),
                composer: sched.composer.as_str(),
                album: sched.album.as_str(),
                meter,
                cycle: Some(&output_cycle),
                tempo: &tempo,
            };
            neume_output::write_multi_voice_midi(
                &voices,
                &args.output,
                bpm,
                ppq,
                &controls_per_voice,
                &midi_meta,
                min_end_tick,
            )?;
        }
        Format::Mpe => {
            let tuning = sched
                .tuning
                .as_deref()
                .and_then(neume_synth::TuningTable::named)
                .unwrap_or_else(|| neume_synth::TuningTable::edo(12));
            let degree_events = voices.iter().flat_map(|(_, pattern)| {
                pattern.events().iter().map(|event| {
                    neume_core::DegreeEvent::new(
                        event.start_tick(),
                        event.duration_ticks(),
                        i32::from(event.pitch()) - i32::from(tuning.base_key),
                        event.velocity(),
                        event.channel(),
                    )
                    .expect("scheduled MIDI events preserve degree-event invariants")
                })
            });
            let degree_pattern = Pattern::from_events(degree_events, project_title.to_owned());
            let tempo = if sched.tempo.len() > 1 {
                flatten_tempo(sched)
            } else {
                Vec::new()
            };
            let controls_owned: Vec<Vec<neume_output::ControlPattern>> = voices
                .iter()
                .map(|(name, pattern)| {
                    let span = if total > 0 {
                        total
                    } else {
                        pattern.duration_ticks()
                    };
                    build_controls(sched, name, pattern, bpm, ppq, span)
                })
                .collect();
            let controls: Vec<neume_output::ControlPattern> =
                controls_owned.into_iter().flatten().collect();
            let midi_meta = neume_output::MidiMetadata {
                title: sched.title.as_str(),
                composer: sched.composer.as_str(),
                album: sched.album.as_str(),
                meter,
                cycle: Some(&output_cycle),
                tempo: &tempo,
            };
            neume_output::write_mpe_with_metadata(
                &degree_pattern,
                &tuning,
                &mpe_channel_pool(),
                &args.output,
                bpm,
                ppq,
                project_title,
                &controls,
                min_end_tick,
                &midi_meta,
            )
            .map_err(|error| CliError::Output(error.to_string()))?;
        }
        Format::Lilypond => {
            return Err(CliError::AmbiguousVoice {
                available: voices.iter().map(|(n, _)| (*n).to_owned()).collect(),
            });
        }
        Format::Musicxml => {
            let opts = neume_output::MusicXmlOptions {
                part_name: project_title,
                part_id: "P1",
                divisions: ppq,
                ppq,
                bar_ticks: scaled_cycle_ticks(sched, ppq),
                meter,
                work_title: sched.title.as_str(),
            };
            neume_output::write_multi_voice_musicxml(&voices, &args.output, &opts)?;
        }
        Format::Rpp => {
            let opts = neume_output::RppOptions {
                bpm,
                ppq,
                bar_ticks: scaled_cycle_ticks(sched, ppq),
                project_title,
            };
            neume_output::write_rpp(&voices, &args.output, &opts)?;
        }
    }
    Ok(())
}

/// Compute the arrangement's total tick count from its section plans.
/// Returns the rightmost section's end-bar times the bar tick count,
/// or 0 if no sections have an explicit bar range. This is the SMF
/// EOT target so every per-voice export ends at the same tick.
fn scaled_cycle(sched: &neume_dsl::Schedule, ppq: u32) -> neume_core::CycleForm {
    let pulse_count = sched.cycle.pulse_count().max(1);
    let scaled =
        i128::from(sched.cycle.pulse_ticks()) * i128::from(ppq) / i128::from(sched.ppq.max(1));
    let max_pulse = neume_core::ticks::Ticks::MAX / neume_core::ticks::Ticks::from(pulse_count);
    let pulse_ticks = scaled.clamp(1, i128::from(max_pulse)) as neume_core::ticks::Ticks;
    neume_core::CycleForm::new(
        pulse_ticks,
        sched.cycle.groups().to_vec(),
        sched.cycle.anchor(),
        sched.cycle.group_labels().to_vec(),
    )
    .expect("scaling a validated cycle preserves its invariants")
}

fn scaled_cycle_ticks(sched: &neume_dsl::Schedule, ppq: u32) -> neume_core::ticks::Ticks {
    scaled_cycle(sched, ppq).cycle_ticks()
}

fn arrangement_total_ticks(sched: &neume_dsl::Schedule, ppq: u32) -> neume_core::ticks::Ticks {
    let bar_ticks = scaled_cycle_ticks(sched, ppq);
    let mut max_end_bar: i64 = 0;
    for section in &sched.sections {
        if let Some(range) = &section.range {
            max_end_bar = max_end_bar.max(range.end);
        }
    }
    max_end_bar.saturating_mul(bar_ticks)
}

fn emit(
    pattern: &Pattern<MidiEvent>,
    args: &ExportArgs,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    min_end_tick: Option<neume_core::ticks::Ticks>,
    meta: &ExportMeta,
) -> Result<(), CliError> {
    match args.format {
        Format::Midi => {
            // Track-name precedence: an explicit `--track-name`, then
            // the schedule `@title`, then the voice/pattern name.
            let midi_track_name: &str = if !args.track_name.is_empty() {
                args.track_name.as_str()
            } else if !meta.title.is_empty() {
                meta.title.as_str()
            } else {
                track_name
            };
            let midi_meta = neume_output::MidiMetadata {
                title: meta.title.as_str(),
                composer: meta.composer.as_str(),
                album: meta.album.as_str(),
                meter: meta.meter,
                cycle: meta.cycle.as_ref(),
                tempo: &meta.tempo,
            };
            neume_output::write_midi_with_metadata_and_bends(
                pattern,
                &meta.bends,
                &args.output,
                bpm,
                ppq,
                midi_track_name,
                &meta.controls,
                min_end_tick,
                &midi_meta,
            )?;
        }
        Format::Mpe => {
            let tuning = meta
                .tuning
                .as_deref()
                .and_then(neume_synth::TuningTable::named)
                .unwrap_or_else(|| neume_synth::TuningTable::edo(12));
            let degrees = pattern.events().iter().map(|event| {
                neume_core::DegreeEvent::new(
                    event.start_tick(),
                    event.duration_ticks(),
                    i32::from(event.pitch()) - i32::from(tuning.base_key),
                    event.velocity(),
                    event.channel(),
                )
                .expect("validated MIDI events preserve degree-event invariants")
            });
            let degree_pattern = Pattern::from_events(degrees, pattern.name.clone());
            let midi_meta = neume_output::MidiMetadata {
                title: meta.title.as_str(),
                composer: meta.composer.as_str(),
                album: meta.album.as_str(),
                meter: meta.meter,
                cycle: meta.cycle.as_ref(),
                tempo: &meta.tempo,
            };
            neume_output::write_mpe_with_metadata(
                &degree_pattern,
                &tuning,
                &mpe_channel_pool(),
                &args.output,
                bpm,
                ppq,
                track_name,
                &meta.controls,
                min_end_tick,
                &midi_meta,
            )
            .map_err(|error| CliError::Output(error.to_string()))?;
        }
        Format::Lilypond => {
            // LilyPond emission is grammar-driven via
            // `pattern_to_lilypond`, which carries no header channel;
            // `@title`/`@composer`/`@album` are not represented in the
            // emitted `.ly` output.
            let _ = (bpm, ppq, track_name);
            let bytes = neume_foreign::pattern_to_lilypond(pattern)
                .map_err(|e| CliError::Output(format!("lilypond emit: {e}")))?;
            std::fs::write(&args.output, bytes)?;
        }
        Format::Musicxml => {
            let part_name = if track_name.is_empty() {
                "neume"
            } else {
                track_name
            };
            let opts = neume_output::MusicXmlOptions {
                part_name,
                part_id: "P1",
                divisions: ppq,
                ppq,
                bar_ticks: meta.bar_ticks,
                meter: meta.meter,
                work_title: meta.title.as_str(),
            };
            neume_output::write_musicxml_with_composer(
                pattern,
                &args.output,
                &opts,
                meta.composer.as_str(),
            )?;
        }
        Format::Rpp => {
            let voice_name = if track_name.is_empty() {
                "neume"
            } else {
                track_name
            };
            let project_title = if meta.title.is_empty() {
                "neume"
            } else {
                meta.title.as_str()
            };
            let opts = neume_output::RppOptions {
                bpm,
                ppq,
                bar_ticks: meta.bar_ticks,
                project_title,
            };
            neume_output::write_rpp(&[(voice_name, pattern)], &args.output, &opts)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic 4-event JSON pattern fixture, mirrored in
    /// `tests/golden/fixture.*`. Changing this fixture requires
    /// re-pinning every golden file.
    const FIXTURE_JSON: &str = r#"{
  "events": [
    {"start_tick": 0, "duration_ticks": 480, "pitch": 60, "velocity": 100, "channel": 0},
    {"start_tick": 480, "duration_ticks": 480, "pitch": 62, "velocity": 100, "channel": 0},
    {"start_tick": 960, "duration_ticks": 480, "pitch": 64, "velocity": 100, "channel": 0},
    {"start_tick": 1440, "duration_ticks": 480, "pitch": 65, "velocity": 100, "channel": 0}
  ],
  "name": "fixture"
}
"#;

    fn run_export_to_temp(format: Format, ext: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("fixture.json");
        std::fs::write(&in_path, FIXTURE_JSON).expect("write input");
        let out_path = dir.path().join(format!("out.{ext}"));
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: "melody".to_owned(),
            provenance: None,
        };
        run(&args).expect("export ok");
        std::fs::read(&out_path).expect("read output")
    }

    #[test]
    fn export_midi_matches_golden() {
        let bytes = run_export_to_temp(Format::Midi, "mid");
        let golden = include_bytes!("../tests/golden/fixture.mid");
        assert_eq!(bytes.as_slice(), golden.as_slice());
    }

    #[test]
    fn export_lilypond_round_trips_pitches() {
        // The Lilypond writer is grammar-driven via `pattern_to_lilypond`;
        // exact byte output is up to the panproto emitter's formatter,
        // so we verify the semantic round-trip (parse back, recover the
        // four scale pitches) rather than pinning whitespace-sensitive
        // bytes.
        use neume_foreign::{Language, Registry, lilypond_to_pattern};
        let bytes = run_export_to_temp(Format::Lilypond, "ly");
        let reg = Registry::new();
        let schema = reg
            .parse(Language::Lilypond, &bytes, "x.ly")
            .expect("parse roundtrip");
        let pat = lilypond_to_pattern(&schema).expect("schema->pattern");
        let pitches: Vec<u8> = pat.events().iter().map(MidiEvent::pitch).collect();
        assert_eq!(pitches, vec![60, 62, 64, 65]);
    }

    #[test]
    fn export_musicxml_matches_golden() {
        let bytes = run_export_to_temp(Format::Musicxml, "musicxml");
        let golden = include_bytes!("../tests/golden/fixture.musicxml");
        assert_eq!(bytes.as_slice(), golden.as_slice());
    }

    #[test]
    fn export_rpp_matches_golden() {
        let bytes = run_export_to_temp(Format::Rpp, "rpp");
        let golden = include_bytes!("../tests/golden/fixture.rpp");
        assert_eq!(bytes.as_slice(), golden.as_slice());
    }

    #[test]
    fn export_provenance_writes_one_content_noop_revision() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("provenance.neu");
        let output = directory.path().join("render.mid");
        let history_dir = directory.path().join("history");
        std::fs::write(&input, "voice lead on drums = \"60 62 64\"\n").unwrap();
        let args = ExportArgs {
            input: input.to_string_lossy().into_owned(),
            output: output.clone(),
            format: Format::Midi,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: String::new(),
            provenance: Some(history_dir.clone()),
        };
        run(&args).unwrap();
        assert!(output.is_file());
        run(&args).unwrap();

        let history = neume_history::History::open(&history_dir).unwrap();
        assert_eq!(history.revisions().unwrap().len(), 1);
        let schema = history.schema_at(history.head().unwrap().unwrap()).unwrap();
        assert!(schema.vertices.values().any(|vertex| {
            vertex.kind.as_ref() == "artifact_digest" || vertex.kind.as_ref() == "render_derivation"
        }));
    }

    /// Export a `.neu` carrying `@title`/`@composer`/`@album` and
    /// return the raw output bytes for the given format.
    fn export_metadata_neu(format: Format, ext: &str, track_name: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("meta.neu");
        std::fs::write(
            &in_path,
            "@title 'Quartet in C'\n@composer 'J. S. Bach'\n@album 'Inventions'\nvoice solo on drums = \"60 62 64 65\"\n",
        )
        .expect("write input");
        let out_path = dir.path().join(format!("out.{ext}"));
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: track_name.to_owned(),
            provenance: None,
        };
        run(&args).expect("export ok");
        std::fs::read(&out_path).expect("read output")
    }

    #[test]
    fn export_metadata_neu_to_musicxml_emits_work_and_creator() {
        let bytes = export_metadata_neu(Format::Musicxml, "musicxml", "");
        let body = String::from_utf8(bytes).expect("utf8");
        assert!(body.contains("<work-title>Quartet in C</work-title>"));
        assert!(body.contains(r#"<creator type="composer">J. S. Bach</creator>"#));
    }

    #[test]
    fn export_metadata_neu_to_midi_names_track_and_credits_composer() {
        use midly::{MetaMessage, Smf, TrackEventKind};
        let bytes = export_metadata_neu(Format::Midi, "mid", "");
        let smf = Smf::parse(&bytes).expect("parse smf");
        let track = &smf.tracks[0];
        let name = track.iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                Some(String::from_utf8_lossy(b).into_owned())
            }
            _ => None,
        });
        assert_eq!(name.as_deref(), Some("Quartet in C"));
        let copyright = track.iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::Copyright(b)) => {
                Some(String::from_utf8_lossy(b).into_owned())
            }
            _ => None,
        });
        assert!(
            copyright
                .as_deref()
                .is_some_and(|c| c.contains("J. S. Bach")),
            "copyright meta missing composer: {copyright:?}"
        );
    }

    #[test]
    fn export_metadata_neu_to_midi_track_name_flag_wins() {
        use midly::{MetaMessage, Smf, TrackEventKind};
        let bytes = export_metadata_neu(Format::Midi, "mid", "solo");
        let smf = Smf::parse(&bytes).expect("parse smf");
        let name = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                Some(String::from_utf8_lossy(b).into_owned())
            }
            _ => None,
        });
        assert_eq!(name.as_deref(), Some("solo"));
    }

    #[test]
    fn export_metadata_neu_to_rpp_sets_projtitle() {
        let bytes = export_metadata_neu(Format::Rpp, "rpp", "");
        let body = String::from_utf8(bytes).expect("utf8");
        assert!(body.contains("PROJTITLE \"Quartet in C\""));
    }

    /// Export an arbitrary `.neu` source string for the given format
    /// and return the raw output bytes.
    fn export_neu_src(src: &str, format: Format, ext: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("meter.neu");
        std::fs::write(&in_path, src).expect("write input");
        let out_path = dir.path().join(format!("out.{ext}"));
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: String::new(),
            provenance: None,
        };
        run(&args).expect("export ok");
        std::fs::read(&out_path).expect("read output")
    }

    #[test]
    fn export_neu_three_four_writes_matching_time_signature() {
        use midly::{MetaMessage, Smf, TrackEventKind};
        let bytes = export_neu_src(
            "@meter 3/4\nvoice k on drums = \"bd\"\n",
            Format::Midi,
            "mid",
        );
        let smf = Smf::parse(&bytes).expect("parse smf");
        let ts = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => Some((n, d)),
            _ => None,
        });
        // 3/4: numerator 3, denominator stored as log2(4) = 2.
        assert_eq!(ts, Some((3, 2)));
    }

    #[test]
    fn export_additive_meter_writes_aggregate_time_signature() {
        use midly::{MetaMessage, Smf, TrackEventKind};
        let bytes = export_neu_src(
            "@meter 2+2+3/8\nvoice k on drums = \"bd\"\n",
            Format::Midi,
            "mid",
        );
        let smf = Smf::parse(&bytes).expect("parse smf");
        let ts = smf.tracks[0].iter().find_map(|event| match event.kind {
            TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => Some((n, d)),
            _ => None,
        });
        assert_eq!(ts, Some((7, 3)));
    }

    #[test]
    fn export_teental_preserves_khali_cycle_marker() {
        use midly::{MetaMessage, Smf, TrackEventKind};
        let bytes = export_neu_src(
            "@cycle hindustani_teental\nvoice tabla on drums = \"bd\"\n",
            Format::Midi,
            "mid",
        );
        let smf = Smf::parse(&bytes).expect("parse smf");
        let mut tick = 0_u32;
        let khali = smf.tracks[0].iter().find_map(|event| {
            tick += u32::from(event.delta);
            match event.kind {
                TrackEventKind::Meta(MetaMessage::Marker(text)) if text == b"cycle:khali" => {
                    Some(tick)
                }
                _ => None,
            }
        });
        assert_eq!(khali, Some(8 * 480));
    }

    #[test]
    fn export_named_tuning_as_mpe_emits_nonzero_per_note_bend() {
        use midly::{MidiMessage, Smf, TrackEventKind};

        let bytes = export_neu_src(
            "@tuning '24edo'\nvoice lead on synth = \"69 70\"\n",
            Format::Mpe,
            "mid",
        );
        let smf = Smf::parse(&bytes).expect("parse MPE SMF");
        let bends: Vec<i16> = smf.tracks[0]
            .iter()
            .filter_map(|event| match event.kind {
                TrackEventKind::Midi {
                    message: MidiMessage::PitchBend { bend },
                    ..
                } => Some(bend.as_int()),
                _ => None,
            })
            .collect();
        assert!(bends.contains(&0));
        assert!(bends.iter().any(|bend| *bend != 0));
    }

    #[test]
    fn export_stochastic_seed_is_byte_reproducible_and_rerollable() {
        fn render(seed: u64) -> Vec<u8> {
            export_neu_src(
                &format!(
                    "@seed {seed}\nvoice lead on synth = weighted_choice [(1, \"60\"), (1, \"67\")] >> weighted_choice :fills [(1, \"62\"), (1, \"69\")]\n"
                ),
                Format::Midi,
                "mid",
            )
        }

        let baseline = render(7);
        assert_eq!(baseline, render(7));
        assert!(
            (8..64).any(|seed| render(seed) != baseline),
            "changing @seed never changed the exported MIDI bytes"
        );
    }

    #[test]
    fn arrangement_padding_uses_grouped_cycle_length() {
        use neume_core::ticks::EIGHTH;

        let prog = neume_dsl::parse(
            "@meter 2+2+3/8\nvoice k on drums = \"bd\"\nsection 'A' cycles 0..2 voices [k]\n",
        )
        .unwrap();
        let sched = neume_dsl::schedule(&prog).unwrap();
        assert_eq!(arrangement_total_ticks(&sched, 480), 2 * 7 * EIGHTH);
    }

    #[test]
    fn export_neu_six_eight_musicxml_bar_uses_meter_length() {
        // Six eighth notes fill one 6/8 bar (6 * 240 = 1440 ticks).
        // With meter-derived bar ticks the measure holds exactly those
        // 1440 ticks; the old fixed-4/4 bar (1920 ticks) would pad a
        // spurious quarter rest to 1920.
        let bytes = export_neu_src(
            "@meter 6/8\nvoice k on drums = \"bd bd bd bd bd bd\"\n",
            Format::Musicxml,
            "musicxml",
        );
        let body = String::from_utf8(bytes).expect("utf8");
        assert_eq!(body.matches("<measure").count(), 1, "one measure expected");
        // divisions == ppq == 480, so an XML <duration> equals its tick
        // count. Summed durations must equal the 6/8 bar, not a 4/4 one.
        let total: i64 = body
            .match_indices("<duration>")
            .map(|(i, _)| {
                let rest = &body[i + "<duration>".len()..];
                let end = rest.find("</duration>").expect("closing tag");
                rest[..end].trim().parse::<i64>().expect("duration int")
            })
            .sum();
        assert_eq!(total, 1440, "measure should span exactly one 6/8 bar");
    }

    #[test]
    fn export_neu_six_eight_musicxml_time_signature_reflects_meter() {
        // A 6/8 @meter must render <time><beats>6</beats>
        // <beat-type>8</beat-type></time> in the MusicXML attributes.
        let bytes = export_neu_src(
            "@meter 6/8\nvoice k on drums = \"bd bd bd bd bd bd\"\n",
            Format::Musicxml,
            "musicxml",
        );
        let body = String::from_utf8(bytes).expect("utf8");
        assert!(body.contains("<beats>6</beats>"), "expected 6/8 beats");
        assert!(
            body.contains("<beat-type>8</beat-type>"),
            "expected 6/8 beat-type"
        );
        assert!(
            !body.contains("<beats>4</beats>"),
            "no stray 4/4 signature expected"
        );
    }

    #[test]
    fn export_neu_default_meter_musicxml_time_is_four_four() {
        let bytes = export_neu_src(
            "voice k on drums = \"bd bd bd bd\"\n",
            Format::Musicxml,
            "musicxml",
        );
        let body = String::from_utf8(bytes).expect("utf8");
        assert!(body.contains("<beats>4</beats>"), "expected 4/4 beats");
        assert!(
            body.contains("<beat-type>4</beat-type>"),
            "expected 4/4 beat-type"
        );
    }

    /// Two-voice `.neu` source shared by the multi-voice export tests.
    const MULTI_VOICE_NEU: &str = "voice a on drums = \"60 62\"\nvoice b on drums = \"64 65\"\n";

    /// Export a two-voice `.neu` with no `--track-name` for `format` and
    /// return the raw output bytes.
    fn export_multi_voice(format: Format, ext: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("multi.neu");
        std::fs::write(&in_path, MULTI_VOICE_NEU).expect("write");
        let out_path = dir.path().join(format!("out.{ext}"));
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: String::new(),
            provenance: None,
        };
        run(&args).expect("multi-voice export ok");
        std::fs::read(&out_path).expect("read output")
    }

    #[test]
    fn export_neu_multi_voice_midi_writes_type1_track_per_voice() {
        use midly::{Format as SmfFormat, MetaMessage, Smf, TrackEventKind};
        let bytes = export_multi_voice(Format::Midi, "mid");
        let smf = Smf::parse(&bytes).expect("parse smf");
        // Type 1 (parallel) header, one conductor track plus one per voice.
        assert_eq!(smf.header.format, SmfFormat::Parallel);
        assert_eq!(smf.tracks.len(), 3, "conductor + two voices");
        let names: Vec<String> = smf
            .tracks
            .iter()
            .filter_map(|t| {
                t.iter().find_map(|e| match e.kind {
                    TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                        Some(String::from_utf8_lossy(b).into_owned())
                    }
                    _ => None,
                })
            })
            .collect();
        assert!(
            names.iter().any(|n| n == "a"),
            "voice a track missing: {names:?}"
        );
        assert!(
            names.iter().any(|n| n == "b"),
            "voice b track missing: {names:?}"
        );
    }

    #[test]
    fn export_neu_multi_voice_musicxml_writes_part_per_voice() {
        let bytes = export_multi_voice(Format::Musicxml, "musicxml");
        let body = String::from_utf8(bytes).expect("utf8");
        // One `<part-name>` per score-part; the root `<score-partwise>`
        // shares a prefix with `<score-part>`, so count the names.
        assert_eq!(
            body.matches("<part-name>").count(),
            2,
            "expected two score-part entries"
        );
        assert!(body.contains("<part-name>a</part-name>"));
        assert!(body.contains("<part-name>b</part-name>"));
    }

    #[test]
    fn export_neu_multi_voice_rpp_writes_track_per_voice() {
        let bytes = export_multi_voice(Format::Rpp, "rpp");
        let body = String::from_utf8(bytes).expect("utf8");
        assert_eq!(body.matches("<TRACK").count(), 2, "expected two RPP tracks");
    }

    #[test]
    fn export_neu_track_name_filter_selects_one_voice_across_formats() {
        use midly::{Format as SmfFormat, Smf};
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("multi.neu");
        std::fs::write(&in_path, MULTI_VOICE_NEU).expect("write");
        let out_path = dir.path().join("one.mid");
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format: Format::Midi,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: "a".to_owned(),
            provenance: None,
        };
        run(&args).expect("single-voice export ok");
        let bytes = std::fs::read(&out_path).expect("read");
        let smf = Smf::parse(&bytes).expect("parse smf");
        // A named filter keeps the single-track Type 0 export.
        assert_eq!(smf.header.format, SmfFormat::SingleTrack);
        assert_eq!(smf.tracks.len(), 1);
    }

    #[test]
    fn export_neu_multi_voice_lilypond_requires_track_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("multi.neu");
        std::fs::write(&in_path, MULTI_VOICE_NEU).expect("write");
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: dir.path().join("out.ly"),
            format: Format::Lilypond,
            bpm: None,
            ppq: None,
            track_name: String::new(),
            provenance: None,
        };
        match run(&args) {
            Err(CliError::AmbiguousVoice { available }) => {
                assert!(available.contains(&"a".to_owned()));
                assert!(available.contains(&"b".to_owned()));
            }
            other => panic!("expected AmbiguousVoice, got {other:?}"),
        }
    }

    #[test]
    fn export_neu_with_unknown_track_name_errors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("one.neu");
        std::fs::write(&in_path, "voice only on drums = \"60\"\n").expect("write");
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: dir.path().join("out.mid"),
            format: Format::Midi,
            bpm: None,
            ppq: None,
            track_name: "ghost".to_owned(),
            provenance: None,
        };
        match run(&args) {
            Err(CliError::UnknownVoice { name }) => assert_eq!(name, "ghost"),
            other => panic!("expected UnknownVoice, got {other:?}"),
        }
    }

    #[test]
    fn export_neu_with_single_voice_auto_selects_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let in_path = dir.path().join("solo.neu");
        std::fs::write(&in_path, "voice solo on drums = \"60 62 64 65\"\n").expect("write");
        let out_path = dir.path().join("solo.mid");
        let args = ExportArgs {
            input: in_path.to_string_lossy().into_owned(),
            output: out_path.clone(),
            format: Format::Midi,
            bpm: Some(120.0),
            ppq: Some(480),
            track_name: String::new(),
            provenance: None,
        };
        run(&args).expect("auto-selects the lone voice");
        let bytes = std::fs::read(&out_path).expect("read");
        assert!(bytes.starts_with(b"MThd"));
    }

    /// Collect every `Controller` event `(cc, value)` in the first track
    /// of an SMF byte stream.
    fn controller_events(bytes: &[u8]) -> Vec<(u8, u8)> {
        use midly::{MidiMessage, Smf, TrackEventKind};
        let smf = Smf::parse(bytes).expect("parse smf");
        smf.tracks[0]
            .iter()
            .filter_map(|e| match e.kind {
                TrackEventKind::Midi {
                    message: MidiMessage::Controller { controller, value },
                    ..
                } => Some((controller.as_int(), value.as_int())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn export_midi_includes_automation_cc() {
        // A voice whose body is an `automate` expression carries no
        // notes but a CC ramp; the MIDI file must contain Controller
        // events at the plan's CC (1 = mod wheel) whose values sweep
        // from the ramp start toward its end.
        let bytes = export_neu_src(
            "voice sweep on drums = automate :linear from 0 to 127 over 4 bars\n",
            Format::Midi,
            "mid",
        );
        let ccs = controller_events(&bytes);
        assert!(!ccs.is_empty(), "expected automation controller events");
        assert!(
            ccs.iter().all(|(cc, _)| *cc == 1),
            "automation CC number should be the mod wheel (1): {ccs:?}"
        );
        let values: Vec<u8> = ccs.iter().map(|(_, v)| *v).collect();
        assert_eq!(*values.first().expect("first"), 0, "ramp starts at 0");
        assert_eq!(*values.last().expect("last"), 127, "ramp ends at 127");
    }

    #[test]
    fn export_midi_includes_modulation_lfo_cc() {
        // A global `mod name = lfo ...` LFO samples across the exported
        // voice, emitting Controller events on its configured CC that
        // vary as the waveform advances.
        let bytes = export_neu_src(
            "mod wob = lfo freq=2.0 shape=sine depth=1.0 cc=74\nvoice k on drums = \"bd bd bd bd\"\n",
            Format::Midi,
            "mid",
        );
        let ccs = controller_events(&bytes);
        assert!(!ccs.is_empty(), "expected modulation controller events");
        assert!(
            ccs.iter().all(|(cc, _)| *cc == 74),
            "modulation CC number should be 74: {ccs:?}"
        );
        let distinct: std::collections::BTreeSet<u8> = ccs.iter().map(|(_, v)| *v).collect();
        assert!(
            distinct.len() > 1,
            "LFO should sweep across multiple values: {distinct:?}"
        );
    }
}
