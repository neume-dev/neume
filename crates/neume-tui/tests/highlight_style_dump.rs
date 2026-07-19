//! Diagnostic: dump the actual cell foregrounds the highlighter
//! produces for a representative neume program. If every cell shows
//! the same fg, highlighting is broken downstream of the tokeniser.

use neume_tui::App;
use neume_tui::widgets::source_pane;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

const SRC: &str = "@bpm 92\n\
bus prophet_soprano : synth 'prophet5'\n\
param prophet_soprano.cutoff = 0.7\n\
voice soprano on prophet_soprano = \"a4 c5 e5 d5\"\n\
section 'fugue' bars 0..16 voices all\n";

#[test]
fn dump_distinct_foregrounds() {
    let mut app = App::new();
    app.load_buffer("scratch.neu", SRC).unwrap();
    let backend = TestBackend::new(120, 10);
    let mut term = Terminal::new(backend).unwrap();
    term.draw(|f| source_pane::draw(f, f.area(), &mut app))
        .unwrap();
    let buf = term.backend().buffer().clone();
    let mut colors: std::collections::BTreeSet<String> = Default::default();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let cell = buf.cell((x, y)).unwrap();
            if cell.symbol() != " " {
                colors.insert(format!("{:?}", cell.fg));
            }
        }
    }
    eprintln!("distinct fgs: {colors:#?}");
    assert!(
        colors.len() >= 3,
        "expected >=3 distinct fg colors; got {colors:?}"
    );
}
