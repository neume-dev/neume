//! Headless rendering smoke tests using `TestBackend`.
//!
//! Each test boots an `App`, renders one frame into a TestBackend
//! buffer, and asserts that the buffer contains the substring the
//! widget is supposed to display. These are smoke tests for layout
//! and content selection; pixel-perfect golden images can be added
//! later via `Buffer::diff` once the layout stabilises.

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use neume_tui::App;
use neume_tui::Mode;

fn render(app: &mut App, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    app.render(&mut terminal).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = buffer.cell((x, y)).unwrap();
            out.push_str(cell.symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn composition_layout_shows_title_and_help_hint() {
    let mut app = App::new();
    app.load_buffer("scratch", "voice kick on drums = \"bd ~ bd ~\"\n")
        .unwrap();
    let buffer = render(&mut app, 100, 24);
    assert!(buffer.contains("neume composition"));
    assert!(buffer.contains("F1 help"));
}

#[test]
fn improv_layout_shows_transport_bar() {
    let mut app = App::new();
    app.load_buffer(
        "scratch",
        "voice kick on drums = \"bd ~ bd ~\"\nsection 'A' bars 0..16 voices [kick]\n",
    )
    .unwrap();
    app.toggle_mode();
    assert_eq!(app.snapshot.mode, Mode::Improv);
    let buffer = render(&mut app, 110, 28);
    assert!(buffer.contains("neume improv"));
    assert!(buffer.contains("BPM"));
    assert!(buffer.contains("bar"));
}

#[test]
fn help_overlay_visible_after_f1() {
    let mut app = App::new();
    app.show_help = true;
    let buffer = render(&mut app, 120, 30);
    assert!(buffer.contains("help"));
    assert!(buffer.contains("F2"));
}
