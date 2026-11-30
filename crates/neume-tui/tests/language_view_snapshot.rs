//! Byte-equality snapshot of the `Ctrl-Shift-L` language-view picker.
//!
//! Complements the modal-lifecycle tests in `e2e_harness.rs`: those
//! prove the picker opens / closes / navigates; this proves the
//! rendered grid (entries, active-view marker, border, title) stays
//! byte-stable across refactors.
//!
//! Regenerate with `UPDATE_SNAPSHOTS=1 cargo test -p neume-tui
//! --test language_view_snapshot`.

use std::path::PathBuf;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

use neume_tui::App;
use neume_tui::language_view::LanguageView;
use neume_tui::widgets;

use neume_foreign::routes::{RouteCapability, RouteDescriptor};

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
        while out.ends_with(' ') {
            out.pop();
        }
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

fn snapshot_path(name: &str) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("tests");
    p.push("snapshots");
    p.push(format!("{name}.txt"));
    p
}

fn assert_snapshot(name: &str, rendered: &str) {
    let path = snapshot_path(name);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
        std::fs::write(&path, rendered).expect("write");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot `{name}` at {}; run UPDATE_SNAPSHOTS=1 cargo test -p neume-tui --test language_view_snapshot",
            path.display()
        )
    });
    assert!(
        expected == rendered,
        "snapshot mismatch for `{name}`\n--- expected ---\n{expected}\n--- actual ---\n{rendered}",
    );
}

#[test]
fn snapshot_language_view_picker_native() {
    let mut app = App::new();
    app.load_buffer(
        "snapshot.neu",
        "@bpm 120\n@title 'Route picker'\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
    )
    .expect("load route witness");
    app.toggle_language_view_menu();
    assert_eq!(app.active_language_view, LanguageView::Neume);
    let s = render_to_string(120, 30, |f| {
        widgets::language_view_picker::draw(f, f.area(), &app);
    });
    assert_snapshot("language_view_picker_native", &s);
}

#[test]
fn snapshot_language_view_picker_lilypond_active() {
    let mut app = App::new();
    app.load_buffer(
        "snapshot.neu",
        "@bpm 120\n@title 'Route picker'\nvoice lead on synth = \"c4 e4 g4 b4\"\n",
    )
    .expect("load route witness");
    assert!(app.switch_language_route(RouteDescriptor {
        capability: RouteCapability::Score,
        target: LanguageView::Lilypond,
    }));
    app.toggle_language_view_menu();
    let s = render_to_string(120, 30, |f| {
        widgets::language_view_picker::draw(f, f.area(), &app);
    });
    assert_snapshot("language_view_picker_lilypond_active", &s);
}
