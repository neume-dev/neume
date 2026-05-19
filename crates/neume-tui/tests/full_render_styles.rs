//! Diagnostic: drive App::render against a complex .neu fixture and
//! verify the rendered source-pane cells actually carry distinct
//! foreground colors. Catches integration drift between the
//! standalone source_pane::draw test and the full mode dispatcher.

use neume_tui::App;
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
