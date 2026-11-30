//! Column-level buffer-snapshot tests for every TUI widget.
//!
//! Each test builds a deterministic fixture, renders the widget into a
//! [`TestBackend`] of a fixed size, dumps the resulting [`Buffer`] to
//! plain text, and asserts the rendered grid matches the checked-in
//! `.txt` snapshot under `tests/snapshots/<widget>.txt`.
//!
//! Regenerate snapshots with `UPDATE_SNAPSHOTS=1 cargo test -p neume-tui`.
//! Hand-rolled (no `insta` dep) so the snapshot files are reviewable
//! in code review and the harness adds no third-party surface.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ringbuf::HeapRb;
use ringbuf::traits::{Producer, Split};

use neume_core::ticks::Ticks;
use neume_engine::scheduler::SchedEvent;
use neume_live::{
    ActiveRampSnapshot, EditRecord, MonitorEvent, RuntimeSnapshot, UndoableCommand,
    VisibilityCommand,
};
use neume_rt::discovery::{PluginCategory, PluginDescriptor, PluginFormat, PresetDescriptor};
use neume_tui::App;
use neume_tui::bridge::snapshot::StatusMessage;
use neume_tui::theme::Theme;
use neume_tui::widgets;

// ---------------------------------------------------------------------
// Snapshot harness
// ---------------------------------------------------------------------

/// Render a closure into a [`Buffer`] of `w x h` and return the column
/// grid as a `\n`-separated `String`. Only the symbol layer is
/// captured; style is intentionally elided so snapshots are
/// theme-independent.
fn render_to_string<F: FnOnce(&mut ratatui::Frame<'_>)>(w: u16, h: u16, draw: F) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(draw).unwrap();
    buffer_to_string(terminal.backend().buffer())
}

fn buffer_to_string(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf.cell((x, y)).unwrap().symbol());
        }
        // Trim trailing spaces per row so snapshots stay compact and
        // diffs are reviewable; layout edges fall on column boundaries
        // anyway.
        while out.ends_with(' ') {
            out.pop();
        }
        out.push('\n');
    }
    out
}

/// Compare a fresh render against the checked-in snapshot file. When
/// `UPDATE_SNAPSHOTS=1` is set in the environment the file is
/// rewritten with the fresh output. On mismatch, the assertion failure
/// includes a unified-style diff.
fn assert_snapshot(name: &str, rendered: &str) {
    let path = snapshot_path(name);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create snapshots dir");
        }
        std::fs::write(&path, rendered).expect("write snapshot");
        return;
    }
    let Ok(expected) = std::fs::read_to_string(&path) else {
        panic!(
            "missing snapshot `{}` at {}\nrun `UPDATE_SNAPSHOTS=1 cargo test -p neume-tui` to create it.\n--- rendered ---\n{rendered}",
            name,
            path.display(),
        );
    };
    let expected_grid = expected.trim_end_matches('\n');
    let rendered_grid = rendered.trim_end_matches('\n');
    assert!(
        expected_grid == rendered_grid,
        "snapshot mismatch for `{name}`\n{diff}\n\nrun `UPDATE_SNAPSHOTS=1 cargo test -p neume-tui` to update.",
        diff = unified_diff(expected_grid, rendered_grid),
    );
}

fn snapshot_path(name: &str) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("tests");
    p.push("snapshots");
    p.push(format!("{name}.txt"));
    p
}

/// Compact unified-style diff: prints every differing line pair with
/// `-` (expected) / `+` (rendered) prefixes plus the line number.
fn unified_diff(expected: &str, actual: &str) -> String {
    let exp_lines: Vec<&str> = expected.lines().collect();
    let act_lines: Vec<&str> = actual.lines().collect();
    let n = exp_lines.len().max(act_lines.len());
    let mut out = String::new();
    out.push_str("--- expected\n+++ rendered\n");
    for i in 0..n {
        let e = exp_lines.get(i).copied().unwrap_or("");
        let a = act_lines.get(i).copied().unwrap_or("");
        if e != a {
            out.push_str(&format!("@@ line {} @@\n-{e}\n+{a}\n", i + 1));
        }
    }
    out
}

// ---------------------------------------------------------------------
// Common fixture sources
// ---------------------------------------------------------------------

/// Canonical small DSL program: drum loop with one section. Used by
/// widgets that need a real `Program` + `Schedule` + `Session`.
const FIXTURE_DRUM_LOOP: &str = "@bpm 110\n\
voice kick on drums = \"bd ~ bd ~\"\n\
voice hat  on drums = \"~ hh ~ hh\"\n\
section 'A' bars 0..4 voices [kick, hat]\n";

/// Canonical larger DSL program: three-voice fugue routed through
/// three Prophet 5 V instances. Mirrors
/// `examples/integrations/vst3/prophet5-fugue/score.neu` but trimmed so the AST
/// inspector renders inside a 120x40 canvas without scrolling.
const FIXTURE_FUGUE_PROPHET5: &str = "@bpm 92\n\
@meter 4/4\n\
@title 'Fugue in A minor'\n\
@click on\n\
@count-in 1 bars\n\
\n\
bus prophet_soprano : synth 'prophet5'\n\
bus prophet_alto    : synth 'prophet5'\n\
bus prophet_bass    : synth 'prophet5'\n\
\n\
param prophet_soprano.cutoff = 0.7\n\
param prophet_alto.cutoff    = 0.5\n\
param prophet_bass.cutoff    = 0.35\n\
\n\
voice soprano on prophet_soprano = \"a4 c5 e5 d5\"\n\
voice alto    on prophet_alto    = \"~ a4 c5 b4\"\n\
voice bass    on prophet_bass    = \"a3 ~ e3 ~\"\n\
\n\
tempo at bar 4 = 96\n\
section 'fugue' bars 0..16 voices all\n";

/// Build an app with the drum-loop program loaded and the runtime +
/// status-message side effects scrubbed so snapshots are byte-stable
/// across machines (audio devices report different sample rates).
fn drum_app() -> App {
    let mut app = App::new();
    app.load_buffer("scratch.neu", FIXTURE_DRUM_LOOP).unwrap();
    deterministic_scrub(&mut app);
    app
}

/// Drop runtime + status-bar side effects of `load_buffer` so the
/// rendered snapshot does not depend on the host's audio device. Any
/// per-test status messages should be reinjected after this call.
fn deterministic_scrub(app: &mut App) {
    // The audio runtime is started by `load_buffer`; drop it so the
    // status bar renders the `runtime: off` branch (no sample-rate /
    // device-name text). The MIDI / scope monitor consumers are owned
    // by the dropped runtime so they go with it.
    app.runtime = None;
    app.snapshot.messages.clear();
    update_runtime(app, |runtime| runtime.voice_count = 0);
}

fn update_runtime(app: &mut App, update: impl FnOnce(&mut RuntimeSnapshot)) {
    let mut runtime = app.snapshot.runtime.clone();
    update(&mut runtime);
    app.snapshot.install_runtime(runtime);
}

/// Build a deterministic plugin descriptor.
fn plugin_descriptor(
    vendor: &str,
    name: &str,
    class_id: &str,
    category: PluginCategory,
) -> PluginDescriptor {
    let sub = match category {
        PluginCategory::Instrument => vec!["Instrument".to_owned(), "Synth".to_owned()],
        PluginCategory::Effect => vec!["Fx".to_owned(), "Reverb".to_owned()],
        PluginCategory::Both => vec!["Instrument".to_owned(), "Fx".to_owned()],
        PluginCategory::Other => vec![],
    };
    PluginDescriptor {
        path: PathBuf::from(format!("/plugins/{vendor}/{name}.vst3")),
        format: PluginFormat::Vst3,
        class_id: class_id.to_owned(),
        name: name.to_owned(),
        vendor: vendor.to_owned(),
        version: "1.0.0".to_owned(),
        category,
        subcategories: sub,
    }
}

// ---------------------------------------------------------------------
// title
// ---------------------------------------------------------------------

#[test]
fn snapshot_title_composition() {
    let app = App::new();
    let s = render_to_string(120, 1, |f| widgets::title::draw(f, f.area(), &app));
    assert_snapshot("title_composition", &s);
}

// ---------------------------------------------------------------------
// status_bar
// ---------------------------------------------------------------------

#[test]
fn snapshot_status_bar_happy_path() {
    let app = drum_app();
    let s = render_to_string(120, 1, |f| widgets::status_bar::draw(f, f.area(), &app));
    assert_snapshot("status_bar_happy_path", &s);
}

#[test]
fn snapshot_status_bar_playing() {
    let mut app = drum_app();
    update_runtime(&mut app, |runtime| runtime.playing = true);
    let s = render_to_string(120, 1, |f| widgets::status_bar::draw(f, f.area(), &app));
    assert_snapshot("status_bar_playing", &s);
}

#[test]
fn snapshot_status_bar_stopped_with_click() {
    let mut app = drum_app();
    app.snapshot.click_enabled = true;
    let s = render_to_string(120, 1, |f| widgets::status_bar::draw(f, f.area(), &app));
    assert_snapshot("status_bar_stopped_with_click", &s);
}

// ---------------------------------------------------------------------
// transport_bar
// ---------------------------------------------------------------------

#[test]
fn snapshot_transport_bar_playing_92() {
    let mut app = App::new();
    update_runtime(&mut app, |runtime| {
        runtime.bpm = 92.0;
        runtime.playing = true;
    });
    let s = render_to_string(120, 1, |f| widgets::transport_bar::draw(f, f.area(), &app));
    assert_snapshot("transport_bar_playing_92", &s);
}

#[test]
fn snapshot_transport_bar_stopped() {
    let app = App::new();
    let s = render_to_string(120, 1, |f| widgets::transport_bar::draw(f, f.area(), &app));
    assert_snapshot("transport_bar_stopped", &s);
}

#[test]
fn snapshot_transport_bar_tempo_ramp() {
    let mut app = App::new();
    update_runtime(&mut app, |runtime| {
        runtime.bpm = 120.0;
        runtime.playing = true;
        runtime.active_ramp = Some(ActiveRampSnapshot {
            target_bpm: 140.0,
            ticks_remaining: 23_040,
        });
    });
    let s = render_to_string(120, 1, |f| widgets::transport_bar::draw(f, f.area(), &app));
    assert_snapshot("transport_bar_tempo_ramp", &s);
}

// ---------------------------------------------------------------------
// session_grid
// ---------------------------------------------------------------------

#[test]
fn snapshot_session_grid() {
    // Three tracks, two scenes, one playing one pending. Build via DSL
    // so the snapshot exercises the full schedule -> session lift.
    let source = "voice kick on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n\
voice hat   on drums = \"hh hh hh hh\"\n\
section 'A' bars 0..2 voices [kick, snare, hat]\n\
section 'B' bars 2..4 voices [kick, snare, hat]\n";
    let mut app = App::new();
    app.load_buffer("scratch", source).unwrap();
    deterministic_scrub(&mut app);
    // Inject a deterministic launch state: track 0 plays scene 0,
    // track 1 has scene 1 pending.
    if let Some(session) = app.snapshot.session.as_ref() {
        let n = session.tracks.len();
        let mut states = vec![neume_tui::bridge::snapshot::TrackPlayState::default(); n];
        if n > 0 {
            states[0].playing = Some(0);
        }
        if n > 1 {
            states[1].pending = Some(1);
        }
        app.snapshot.track_states = states;
    }
    let s = render_to_string(120, 12, |f| widgets::session_grid::draw(f, f.area(), &app));
    assert_snapshot("session_grid", &s);
}

// ---------------------------------------------------------------------
// meter_strip
// ---------------------------------------------------------------------

#[test]
fn snapshot_meter_strip_three_tracks() {
    let source = "voice kick on drums = \"bd ~ bd ~\"\n\
voice snare on drums = \"~ sn ~ sn\"\n\
voice hat   on drums = \"hh hh hh hh\"\n\
section 'A' bars 0..2 voices [kick, snare, hat]\n";
    let mut app = App::new();
    app.load_buffer("scratch", source).unwrap();
    deterministic_scrub(&mut app);
    let n = app.snapshot.session.as_ref().map_or(0, |s| s.tracks.len());
    // Distinct true-peak levels (low / mid / hot) and LUFS readings.
    let mut peaks = Vec::with_capacity(n);
    let mut lufs = Vec::with_capacity(n);
    for i in 0..n {
        let p = match i % 3 {
            0 => (-54.0_f32, -52.0),
            1 => (-26.0, -24.0),
            _ => (-1.5, -1.0),
        };
        peaks.push(p);
        lufs.push(-18.0 + (i as f32) * 2.5);
    }
    update_runtime(&mut app, |runtime| {
        runtime.track_true_peak = peaks;
        runtime.track_lufs_short_term = lufs;
    });
    let s = render_to_string(120, 10, |f| widgets::meter_strip::draw(f, f.area(), &app));
    assert_snapshot("meter_strip_three_tracks", &s);
}

// ---------------------------------------------------------------------
// timeline
// ---------------------------------------------------------------------

#[test]
fn snapshot_timeline_four_bars_one_section() {
    let mut app = drum_app();
    // Position the head inside section A so the rendered marker is
    // highlighted.
    let tick =
        i64::from(app.snapshot.transport.ppq) * i64::from(app.snapshot.transport.beats_per_bar) * 2;
    update_runtime(&mut app, |runtime| runtime.transport_tick = tick);
    let s = render_to_string(120, 3, |f| widgets::timeline::draw(f, f.area(), &app));
    assert_snapshot("timeline_four_bars_one_section", &s);
}

// ---------------------------------------------------------------------
// transform_chain
// ---------------------------------------------------------------------

#[test]
fn snapshot_transform_chain_two_transforms() {
    let source = "voice lead on synth = \"c4 e4 g4\" |> humanize(5) |> swing(0.55)\n";
    let mut app = App::new();
    app.load_buffer("scratch", source).unwrap();
    deterministic_scrub(&mut app);
    let s = render_to_string(120, 3, |f| {
        widgets::transform_chain::draw(f, f.area(), &app);
    });
    assert_snapshot("transform_chain_two_transforms", &s);
}

// ---------------------------------------------------------------------
// handler_pane
// ---------------------------------------------------------------------

#[test]
fn snapshot_handler_pane_one_kernel() {
    let source = "voice lead on synth = \"c4 e4 g4\"\nimprov kernel echo on lead seed 7\n";
    let mut app = App::new();
    app.load_buffer("scratch", source).unwrap();
    deterministic_scrub(&mut app);
    let s = render_to_string(120, 6, |f| widgets::handler_pane::draw(f, f.area(), &app));
    assert_snapshot("handler_pane_one_kernel", &s);
}

// ---------------------------------------------------------------------
// ast_inspector
// ---------------------------------------------------------------------

#[test]
fn snapshot_ast_inspector_fugue_prophet5() {
    let mut app = App::new();
    app.load_buffer("fugue.neu", FIXTURE_FUGUE_PROPHET5)
        .unwrap();
    deterministic_scrub(&mut app);
    let s = render_to_string(120, 40, |f| {
        widgets::ast_inspector::draw(f, f.area(), &mut app);
    });
    assert_snapshot("ast_inspector_fugue_prophet5", &s);
}

// ---------------------------------------------------------------------
// log_pane
// ---------------------------------------------------------------------

#[test]
fn snapshot_log_pane_three_messages_one_error() {
    let mut app = App::new();
    app.snapshot.messages.push_back(StatusMessage {
        text: "loaded scratch.neu".into(),
        error: false,
    });
    app.snapshot.messages.push_back(StatusMessage {
        text: "audio engine started @ 48000 Hz".into(),
        error: false,
    });
    app.snapshot.messages.push_back(StatusMessage {
        text: "schedule error: unknown transform `humaize`".into(),
        error: true,
    });
    let s = render_to_string(120, 12, |f| widgets::log_pane::draw(f, f.area(), &app));
    assert_snapshot("log_pane_three_messages_one_error", &s);
}

// ---------------------------------------------------------------------
// genre_tree
// ---------------------------------------------------------------------

#[test]
fn snapshot_genre_tree_two_genres() {
    let mut app = App::new();
    app.snapshot.popup = Some(
        "genres:\n  - house\n      key: a minor\n      bpm: 122\n  - dnb\n      key: g minor\n      bpm: 174"
            .to_owned(),
    );
    let s = render_to_string(80, 20, |f| widgets::genre_tree::draw(f, f.area(), &app));
    assert_snapshot("genre_tree_two_genres", &s);
}

// ---------------------------------------------------------------------
// help_overlay - one snapshot per tab
// ---------------------------------------------------------------------

fn snapshot_help_tab(name: &str, tab: usize) {
    let mut app = App::new();
    app.show_help = true;
    app.help_tab = tab;
    app.help_scroll = 0;
    let s = render_to_string(120, 30, |f| widgets::help_overlay::draw(f, f.area(), &app));
    assert_snapshot(name, &s);
}

#[test]
fn snapshot_help_overlay_getting_started() {
    snapshot_help_tab("help_overlay_getting_started", 0);
}

#[test]
fn snapshot_help_overlay_composition() {
    snapshot_help_tab("help_overlay_composition", 1);
}

#[test]
fn snapshot_help_overlay_improv() {
    snapshot_help_tab("help_overlay_improv", 2);
}

#[test]
fn snapshot_help_overlay_mixer() {
    snapshot_help_tab("help_overlay_mixer", 3);
}

#[test]
fn snapshot_help_overlay_sends() {
    snapshot_help_tab("help_overlay_sends", 4);
}

#[test]
fn snapshot_help_overlay_inspection() {
    snapshot_help_tab("help_overlay_inspection", 5);
}

#[test]
fn snapshot_help_overlay_midi() {
    snapshot_help_tab("help_overlay_midi", 6);
}

#[test]
fn snapshot_help_overlay_keymap() {
    snapshot_help_tab("help_overlay_keymap", 7);
}

#[test]
fn snapshot_help_overlay_cheat_sheet() {
    snapshot_help_tab("help_overlay_cheat_sheet", 8);
}

// ---------------------------------------------------------------------
// diagnostic_pane
// ---------------------------------------------------------------------

#[test]
fn snapshot_diagnostic_pane_parse_error() {
    // A schedule-time error (unknown transform) surfaces a diagnostic whose
    // snippet shows the offending source line and a caret marker.
    let source = "voice kick on drums = \"bd ~\" |> humaize(5)\n";
    let mut app = App::new();
    let _ = app.load_buffer("scratch.neu", source);
    deterministic_scrub(&mut app);
    assert!(
        app.loaded
            .as_ref()
            .and_then(|l| l.diagnostic.as_ref())
            .is_some(),
        "fixture must produce a diagnostic",
    );
    let s = render_to_string(120, 20, |f| {
        widgets::diagnostic_pane::draw(f, f.area(), &app);
    });
    assert_snapshot("diagnostic_pane_parse_error", &s);
}

// ---------------------------------------------------------------------
// command_bar
// ---------------------------------------------------------------------

#[test]
fn snapshot_command_bar_closed() {
    let app = App::new();
    let s = render_to_string(120, 3, |f| widgets::command_bar::draw(f, f.area(), &app));
    assert_snapshot("command_bar_closed", &s);
}

#[test]
fn snapshot_command_bar_open_with_text() {
    let mut app = App::new();
    app.open_command_bar();
    app.command_text.push_str("vol kick -3");
    app.command_cursor = app.command_text.chars().count();
    let s = render_to_string(120, 3, |f| widgets::command_bar::draw(f, f.area(), &app));
    assert_snapshot("command_bar_open_with_text", &s);
}

#[test]
fn snapshot_command_bar_open_with_pending_status() {
    let mut app = App::new();
    app.open_command_bar();
    app.command_text.push_str("save-project");
    app.command_cursor = app.command_text.chars().count();
    app.snapshot.push_message("saving project …", false);
    let s = render_to_string(120, 3, |f| widgets::command_bar::draw(f, f.area(), &app));
    assert_snapshot("command_bar_open_with_pending_status", &s);
}

// ---------------------------------------------------------------------
// tutorial_overlay
// ---------------------------------------------------------------------

#[test]
fn snapshot_tutorial_step_0() {
    let mut app = App::new();
    app.tutorial_step = Some(0);
    let s = render_to_string(120, 30, |f| {
        widgets::tutorial_overlay::draw(f, f.area(), &app);
    });
    assert_snapshot("tutorial_step_0", &s);
}

#[test]
fn snapshot_tutorial_step_5() {
    let mut app = App::new();
    app.tutorial_step = Some(5);
    let s = render_to_string(120, 30, |f| {
        widgets::tutorial_overlay::draw(f, f.area(), &app);
    });
    assert_snapshot("tutorial_step_5", &s);
}

#[test]
fn snapshot_tutorial_step_last() {
    let last = widgets::tutorial_overlay::steps().len() - 1;
    let mut app = App::new();
    app.tutorial_step = Some(last);
    let s = render_to_string(120, 30, |f| {
        widgets::tutorial_overlay::draw(f, f.area(), &app);
    });
    assert_snapshot("tutorial_step_last", &s);
}

// ---------------------------------------------------------------------
// plugin_pane
// ---------------------------------------------------------------------

#[test]
fn snapshot_plugin_pane_no_runtime_focus_track() {
    // Without a live runtime the pane renders the "no plugin
    // instrument" branch. Attaching a real runtime + plugin host to a
    // headless test would spin up audio + dlopen system plugins, which
    // is out of scope for a buffer-snapshot harness. The branch
    // exercised here is the one the operator sees when their focused
    // track has no `bus ... : vst3 ...` instrument declared.
    let mut app = drum_app();
    app.show_plugin_pane = true;
    let s = render_to_string(120, 30, |f| widgets::plugin_pane::draw(f, f.area(), &app));
    assert_snapshot("plugin_pane_no_instrument", &s);
}

// ---------------------------------------------------------------------
// instrument_picker
// ---------------------------------------------------------------------

fn fixture_instrument_cache() -> Vec<PluginDescriptor> {
    vec![
        plugin_descriptor(
            "Arturia",
            "Prophet-5 V",
            "ARTURIA-PROPHET5-001",
            PluginCategory::Instrument,
        ),
        plugin_descriptor(
            "Arturia",
            "Mini V",
            "ARTURIA-MINIV-002",
            PluginCategory::Instrument,
        ),
        plugin_descriptor("u-he", "Diva", "UHE-DIVA-001", PluginCategory::Instrument),
        plugin_descriptor("u-he", "Hive", "UHE-HIVE-002", PluginCategory::Instrument),
    ]
}

#[test]
fn snapshot_instrument_picker_collapsed_root() {
    let mut app = App::new();
    app.instrument_picker.open = true;
    app.instrument_picker.set_cache(fixture_instrument_cache());
    let s = render_to_string(120, 30, |f| {
        widgets::instrument_picker::draw(f, f.area(), &app);
    });
    assert_snapshot("instrument_picker_collapsed_root", &s);
}

#[test]
fn snapshot_instrument_picker_expanded_vendor() {
    let mut app = App::new();
    app.instrument_picker.open = true;
    app.instrument_picker.set_cache(fixture_instrument_cache());
    // Expand every vendor at depth 0.
    app.instrument_picker.expanded.insert(vec![0]);
    app.instrument_picker.expanded.insert(vec![1]);
    let s = render_to_string(120, 30, |f| {
        widgets::instrument_picker::draw(f, f.area(), &app);
    });
    assert_snapshot("instrument_picker_expanded_vendor", &s);
}

// ---------------------------------------------------------------------
// effect_picker
// ---------------------------------------------------------------------

#[test]
fn snapshot_effect_picker_collapsed_root() {
    let mut app = App::new();
    app.effect_picker.open = true;
    app.plugin_cache = vec![
        plugin_descriptor(
            "Valhalla",
            "VintageVerb",
            "VALHALLA-VV-001",
            PluginCategory::Effect,
        ),
        plugin_descriptor(
            "Valhalla",
            "Delay",
            "VALHALLA-DL-002",
            PluginCategory::Effect,
        ),
        plugin_descriptor(
            "FabFilter",
            "Pro-Q 3",
            "FABFILTER-Q3-001",
            PluginCategory::Effect,
        ),
        plugin_descriptor(
            "FabFilter",
            "Pro-L 2",
            "FABFILTER-L2-002",
            PluginCategory::Effect,
        ),
    ];
    // Collapse all vendors so the snapshot shows the root view.
    app.effect_picker
        .collapsed_vendors
        .insert("Valhalla".into());
    app.effect_picker
        .collapsed_vendors
        .insert("FabFilter".into());
    let s = render_to_string(120, 30, |f| widgets::effect_picker::draw(f, f.area(), &app));
    assert_snapshot("effect_picker_collapsed_root", &s);
}

// ---------------------------------------------------------------------
// preset_picker
// ---------------------------------------------------------------------

fn preset_descriptor(name: &str, class_id: &str, cat: &[&str]) -> PresetDescriptor {
    PresetDescriptor {
        path: PathBuf::from(format!("/presets/{}/{}.vstpreset", cat.join("/"), name)),
        class_id_hex: class_id.to_owned(),
        name: name.to_owned(),
        category_path: cat.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[test]
fn snapshot_preset_picker_three_presets() {
    let presets = vec![
        preset_descriptor(
            "Soft Pad",
            "ARTURIA-PROPHET5-001",
            &["Arturia", "Prophet-5 V", "Pad"],
        ),
        preset_descriptor(
            "Glassy Lead",
            "ARTURIA-PROPHET5-001",
            &["Arturia", "Prophet-5 V", "Lead"],
        ),
        preset_descriptor(
            "Sub Bass",
            "ARTURIA-PROPHET5-001",
            &["Arturia", "Prophet-5 V", "Bass"],
        ),
    ];
    let picker = widgets::preset_picker::PresetPicker::new(
        "prophet_alto".into(),
        2,
        Some("Prophet-5 V (Arturia)".into()),
        "ARTURIA-PROPHET5-001".into(),
        presets,
    );
    let theme = Theme::default();
    let s = render_to_string(120, 30, |f| {
        widgets::preset_picker::draw(f, f.area(), &picker, &theme);
    });
    assert_snapshot("preset_picker_three_presets", &s);
}

// ---------------------------------------------------------------------
// spectrum
// ---------------------------------------------------------------------

#[test]
fn snapshot_spectrum_synthetic_sine() {
    let mut app = App::new();
    // Synthesise a frame: one bin near 1 kHz at 0 dBFS, slow rolloff
    // elsewhere. Sample rate 48 kHz, fft 2048 -> bin 1024 ~ 24 kHz; bin
    // for 1 kHz at sr/fft = 23.44 Hz/bin is bin 43.
    let mut bins = vec![-80.0_f32; 1025];
    for (i, b) in bins.iter_mut().enumerate() {
        let hz = (i as f32) * 48_000.0 / 2048.0;
        let from_1k = (hz - 1000.0).abs();
        *b = (-80.0 + (-from_1k / 80.0)).max(-80.0);
        if (40..=46).contains(&i) {
            *b = -3.0;
        }
    }
    let frame = neume_dsp::SpectrumFrame {
        bins,
        sample_rate: 48_000.0,
        fft_size: 2048,
        weighting: neume_dsp::Weighting::Z,
    };
    update_runtime(&mut app, |runtime| {
        runtime.master_spectrum = Some(Arc::new(frame));
    });
    let s = render_to_string(100, 18, |f| widgets::spectrum::draw(f, f.area(), &app));
    assert_snapshot("spectrum_synthetic_sine", &s);
}

// ---------------------------------------------------------------------
// lufs
// ---------------------------------------------------------------------

#[test]
fn snapshot_lufs_canonical_values() {
    let mut app = App::new();
    update_runtime(&mut app, |runtime| {
        runtime.master_lufs_momentary = -14.20;
        runtime.master_lufs_short_term = -16.30;
        runtime.master_lufs_integrated = -23.10;
        runtime.master_true_peak_l = -1.50;
        runtime.master_true_peak_r = -1.40;
    });
    // Deterministic seeded sine-shaped history.
    for i in 0..60 {
        app.snapshot
            .master_lufs_history
            .push_back(-23.0 + ((i as f32) * 0.25).sin() * 4.0);
    }
    let s = render_to_string(80, 18, |f| widgets::lufs::draw(f, f.area(), &app));
    assert_snapshot("lufs_canonical_values", &s);
}

// ---------------------------------------------------------------------
// scope
// ---------------------------------------------------------------------

#[test]
fn snapshot_scope_synthetic_sine() {
    let mut scope = widgets::scope::Scope::new();
    // Push a deterministic 440 Hz sine through the master tap. The ring
    // capacity is sized for the sample rate.
    let rb = HeapRb::<f32>::new(48_000);
    let (mut prod, cons) = rb.split();
    scope.set_master_consumer(cons);
    let sr = 48_000.0_f32;
    let freq = 440.0_f32;
    let n = 4_800; // 100 ms of stereo audio (interleaved) -> 4800 samples
    for i in 0..n {
        let t = (i / 2) as f32 / sr;
        let s = (2.0 * std::f32::consts::PI * freq * t).sin() * 0.6;
        let _ = prod.try_push(s);
    }
    scope.drain();
    let theme = Theme::default();
    let s = render_to_string(100, 18, |f| {
        widgets::scope::draw(f, f.area(), &scope, &theme);
    });
    assert_snapshot("scope_synthetic_sine", &s);
}

// ---------------------------------------------------------------------
// midi_monitor
// ---------------------------------------------------------------------

#[test]
fn snapshot_midi_monitor_three_events() {
    let mut monitor = widgets::midi_monitor::MidiMonitor::new();
    monitor.events.push_back(MonitorEvent {
        tick: Ticks::from(0_i64),
        frame_offset: 0,
        wall_clock: UNIX_EPOCH + Duration::from_millis(3_142),
        source_track: Some(0),
        source_name: "kick".into(),
        destination: "synth:drums".into(),
        event: SchedEvent::NoteOn {
            channel: 9,
            key: 36,
            velocity: 100,
            destination: "synth:drums".into(),
        },
    });
    monitor.events.push_back(MonitorEvent {
        tick: Ticks::from(240_i64),
        frame_offset: 0,
        wall_clock: UNIX_EPOCH + Duration::from_millis(3_392),
        source_track: Some(1),
        source_name: "lead".into(),
        destination: "vst3:Prophet-5 V".into(),
        event: SchedEvent::Cc {
            channel: 0,
            cc: 74,
            value: 64,
            destination: "vst3:Prophet-5 V".into(),
        },
    });
    monitor.events.push_back(MonitorEvent {
        tick: Ticks::from(480_i64),
        frame_offset: 0,
        wall_clock: UNIX_EPOCH + Duration::from_millis(3_642),
        source_track: None,
        source_name: "master".into(),
        destination: String::new(),
        event: SchedEvent::PitchBend {
            channel: 0,
            value: 4_096,
            destination: String::new().into(),
        },
    });
    let theme = Theme::default();
    let s = render_to_string(120, 10, |f| {
        widgets::midi_monitor::draw(f, f.area(), &monitor, &theme);
    });
    assert_snapshot("midi_monitor_three_events", &s);
}

// ---------------------------------------------------------------------
// undo_list
// ---------------------------------------------------------------------

#[test]
fn snapshot_undo_list_three_records() {
    let records = vec![
        EditRecord::Undoable {
            forward: UndoableCommand::ToggleMute { track: 0 },
            inverse: UndoableCommand::ToggleMute { track: 0 },
            label: "mute kick".into(),
            timestamp_secs: 1_700_000_000,
        },
        EditRecord::Visibility {
            command: VisibilityCommand::Play,
            label: "play".into(),
            timestamp_secs: 1_700_000_005,
        },
        EditRecord::Undoable {
            forward: UndoableCommand::SetVolume { track: 1, db: -3.0 },
            inverse: UndoableCommand::SetVolume { track: 1, db: 0.0 },
            label: "vol snare -3".into(),
            timestamp_secs: 1_700_000_012,
        },
    ];
    let state = widgets::undo_list::UndoListState::new(records);
    let theme = Theme::default();
    let area = Rect::new(0, 0, 60, 12);
    let s = render_to_string(60, 12, |f| {
        widgets::undo_list::render(f, area, &state, &theme);
    });
    assert_snapshot("undo_list_three_records", &s);
}
