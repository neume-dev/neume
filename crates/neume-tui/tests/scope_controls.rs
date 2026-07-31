//! Scope-control and per-track meter wiring tests.

use crossterm::event::KeyCode;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use neume_tui::App;
use neume_tui::event::key;
use neume_tui::widgets;
use neume_tui::widgets::scope::{AmplitudeScale, TimeWindow};

fn app() -> App {
    widgets::instrument_picker::skip_plugin_scan_for_tests();
    App::new()
}

fn render_meter_strip(app: &App) -> String {
    let backend = TestBackend::new(100, 8);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| widgets::meter_strip::draw(frame, frame.area(), app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer.cell((x, y)).unwrap().symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn track_true_peak_drives_distinct_meter_fills() {
    let mut app = app();
    app.load_buffer(
        "scratch",
        concat!(
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "voice snare on drums = \"~ sn ~ sn\"\n",
            "voice hat on drums = \"hh hh hh hh\"\n",
        ),
    )
    .unwrap();
    let mut runtime = app.snapshot.runtime.clone();
    runtime.track_true_peak = vec![(-54.0, -52.0), (-26.0, -24.0), (-1.5, -1.0)];
    app.snapshot.install_runtime(runtime);

    let rendered = render_meter_strip(&app);
    assert!(rendered.contains("▓░░░░░░░"), "{rendered}");
    assert!(rendered.contains("▓▓▓▓▓░░░"), "{rendered}");
    assert!(rendered.contains("▓▓▓▓▓▓▓▓"), "{rendered}");
}

#[test]
fn scope_subcommands_control_all_display_settings() {
    let mut app = app();
    assert_eq!(app.scope.time_window, TimeWindow::Ms100);
    assert!(matches!(app.scope.amp_scale, AmplitudeScale::Auto));
    assert!(!app.scope.trigger.enabled);

    app.run_command_line("scope window");
    assert!(app.show_scope);
    assert_eq!(app.scope.time_window, TimeWindow::Sec1);

    app.run_command_line("scope scale");
    assert!(matches!(
        app.scope.amp_scale,
        AmplitudeScale::FixedDbfs(-6.0)
    ));

    app.run_command_line("scope trigger");
    assert!(app.scope.trigger.enabled);
}

#[test]
fn scope_local_keys_control_all_display_settings() {
    let mut app = app();
    app.show_scope = true;

    app.handle_event(&key(KeyCode::Char('w')));
    assert_eq!(app.scope.time_window, TimeWindow::Sec1);

    app.handle_event(&key(KeyCode::Char('a')));
    assert!(matches!(
        app.scope.amp_scale,
        AmplitudeScale::FixedDbfs(-6.0)
    ));

    app.handle_event(&key(KeyCode::Char('t')));
    assert!(app.scope.trigger.enabled);
}

#[test]
fn popup_modal_has_priority_over_scope_local_keys() {
    let mut app = app();
    app.show_scope = true;
    app.snapshot.popup = Some("modal".to_owned());
    let before = app.scope.time_window;

    app.handle_event(&key(KeyCode::Char('w')));

    assert_eq!(app.scope.time_window, before);
}
