//! Diagnostic: drive App::render against a complex .neu fixture and
//! verify the rendered source-pane cells actually carry distinct
//! foreground colors. Catches integration drift between the
//! standalone source_pane::draw test and the full mode dispatcher.

use crossterm::event::KeyCode;
use neume_tui::App;
use neume_tui::event::key;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

const FUGUE: &str = "@bpm 92\n\
@meter 4/4\n\
@title 'Fugue in A minor'\n\
\n\
bus prophet_soprano : synth 'prophet5'\n\
bus prophet_alto    : synth 'prophet5'\n\
\n\
param prophet_soprano.cutoff = 0.7\n\
param prophet_alto.cutoff    = 0.5\n\
\n\
voice soprano on prophet_soprano = \"a4 c5 e5 d5\"\n\
voice alto    on prophet_alto    = \"~ a4 c5 b4\"\n\
\n\
tempo at bar 4 = 96\n\
section 'fugue' bars 0..16 voices all\n";

#[test]
fn full_render_produces_varied_source_pane_styles() {
    let mut app = App::new();
    app.load_buffer("scratch.neu", FUGUE).unwrap();
    // Drop the runtime side effects so the test stays hermetic.
    app.runtime = None;
    let backend = TestBackend::new(160, 30);
    let mut term = Terminal::new(backend).unwrap();
    app.render(&mut term).expect("render");
    let buf = term.backend().buffer().clone();
    let mut fgs: std::collections::BTreeSet<String> = Default::default();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let cell = buf.cell((x, y)).unwrap();
            if !cell.symbol().trim().is_empty() {
                fgs.insert(format!("{:?}", cell.fg));
            }
        }
    }
    eprintln!("fgs through full render: {fgs:#?}");
    assert!(
        fgs.len() >= 5,
        "expected >=5 distinct fgs in fully rendered TUI; got {fgs:?}",
    );
}

#[test]
fn mute_badge_renders_after_toggling_mute_in_improv() {
    let mut app = App::new();
    app.load_buffer("scratch.neu", "voice kick on drums = \"bd ~ bd ~\"\n")
        .unwrap();
    // Enter improv mode, then toggle mute on the cursor track.
    app.handle_event(&key(KeyCode::F(2)));
    app.handle_event(&key(KeyCode::Char('m')));
    assert!(
        app.snapshot.track_states.first().is_some_and(|s| s.mute),
        "the m key flips the UI-side mute mirror"
    );
    assert_eq!(
        app.snapshot.last_message().map(|m| m.text.as_str()),
        Some("mute t0"),
        "toggling mute pushes a status message the status bar renders"
    );
    // Drop the runtime side effects so the render stays hermetic.
    app.runtime = None;
    let backend = TestBackend::new(120, 24);
    let mut term = Terminal::new(backend).unwrap();
    app.render(&mut term).expect("render");
    let buf = term.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            text.push_str(buf.cell((x, y)).unwrap().symbol());
        }
        text.push('\n');
    }
    // A muted (but not soloed / armed) track shows the badge trio "M··".
    assert!(
        text.contains("M\u{00b7}\u{00b7}"),
        "muted track shows an active M badge in the session grid:\n{text}"
    );
}
