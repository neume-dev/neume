//! Timeline pane: section markers + bar lines, with the current play
//! head superimposed.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use neume_dsl::ast::{BarRange, SectionUnit, Stmt};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the timeline.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Timeline);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" timeline ")
        .title_style(theme.style(Role::Section));

    let sections = collect_sections(app);
    let head_bar = current_bar(app);
    let line = render_line(app, &sections, head_bar);
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn collect_sections(app: &App) -> Vec<(String, Option<BarRange>)> {
    let Some(prog) = app.snapshot.program.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for stmt in &prog.statements {
        if let Stmt::SectionDecl {
            name, unit, range, ..
        } = stmt
        {
            if matches!(
                unit,
                SectionUnit::Bars | SectionUnit::Cycles | SectionUnit::Gongans
            ) {
                out.push((name.clone(), *range));
            } else {
                out.push((name.clone(), None));
            }
        }
    }
    out
}

fn current_bar(app: &App) -> u32 {
    let grid = &app.snapshot.transport;
    let ppq = u64::from(grid.ppq.max(1));
    let bpb = u64::from(grid.beats_per_bar.max(1));
    let bar = (app.snapshot.effective_transport_tick().max(0) as u64) / (ppq * bpb);
    u32::try_from(bar).unwrap_or(u32::MAX)
}

fn render_line(app: &App, sections: &[(String, Option<BarRange>)], head_bar: u32) -> Line<'static> {
    if sections.is_empty() {
        return Line::from(Span::styled(
            format!(" bar {head_bar} (no sections) "),
            app.theme.style(Role::ForegroundDim),
        ));
    }
    let mut spans = Vec::new();
    for (name, range) in sections {
        let range_text =
            range.map_or_else(|| "free".to_owned(), |r| format!("{}..{}", r.start, r.end));
        let highlight =
            range.is_some_and(|r| i64::from(head_bar) >= r.start && i64::from(head_bar) < r.end);
        let style = if highlight {
            app.theme.style(Role::Playing)
        } else {
            app.theme.style(Role::Section)
        };
        spans.push(Span::styled(format!(" {name}[{range_text}] "), style));
        spans.push(Span::styled("│", app.theme.style(Role::ForegroundDim)));
    }
    spans.push(Span::styled(
        format!(" ▶ bar {head_bar} "),
        app.theme.style(Role::Clock),
    ));
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_without_panic_empty() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }

    #[test]
    fn renders_without_panic_loaded() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let _ = app.load_buffer("test", "voice v on drums = \"60 62 64 65\"\n");
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
    }
}
