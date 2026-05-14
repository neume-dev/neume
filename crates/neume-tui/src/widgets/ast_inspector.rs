//! AST inspector pane.
//!
//! Renders the walked program as a tree using `tui-tree-widget`. Each
//! statement is one top-level branch; expression bodies fold inside.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph};

use neume_dsl::{Program, Stmt};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the AST inspector as an indented outline. We deliberately
/// render the panel ourselves rather than reach through
/// `tui_tree_widget` so the surrounding `ratatui` block and the inner
/// content share one style universe.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::Ast);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" ast / outline ")
        .title_style(theme.style(Role::Section));

    let lines: Vec<Line<'static>> = match app.snapshot.program.as_ref() {
        Some(prog) => program_to_lines(prog, theme),
        None => vec![Line::from(ratatui::text::Span::styled(
            "(no program loaded)".to_owned(),
            theme.style(Role::ForegroundDim),
        ))],
    };
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn program_to_lines(prog: &Program, theme: &crate::theme::Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(prog.statements.len());
    for stmt in &prog.statements {
        let (glyph, role) = stmt_decoration(stmt);
        let label = stmt_label(stmt);
        lines.push(Line::from(vec![
            ratatui::text::Span::styled(format!(" {glyph} "), theme.style(role)),
            ratatui::text::Span::styled(label, theme.style(Role::Foreground)),
        ]));
    }
    lines
}

fn stmt_decoration(stmt: &Stmt) -> (&'static str, Role) {
    match stmt {
        Stmt::VoiceDecl { .. } => ("♪", Role::Voice),
        Stmt::SectionDecl { .. } => ("▦", Role::Section),
        Stmt::LoopDecl { .. } => ("⟳", Role::Section),
        Stmt::LensDecl { .. } => ("~", Role::Lens),
        Stmt::ImprovDecl { .. } => ("λ", Role::Kernel),
        Stmt::BusDecl { .. } | Stmt::DeviceDecl { .. } | Stmt::SendDecl { .. } => {
            ("▸", Role::Device)
        }
        Stmt::Directive { .. } | Stmt::HookDecl { .. } => ("@", Role::Clock),
        _ => ("·", Role::ForegroundDim),
    }
}

fn stmt_label(stmt: &Stmt) -> String {
    match stmt {
        Stmt::Directive { name, .. } => format!("@{name}"),
        Stmt::TheoryDecl { axis, .. } => format!("theory {axis}"),
        Stmt::BusDecl { name, .. } => format!("bus {name}"),
        Stmt::VoiceDecl { name, bus, .. } => format!("voice {name} on {bus}"),
        Stmt::SectionDecl { name, .. } => format!("section '{name}'"),
        Stmt::LoopDecl { name, .. } => format!("loop '{name}'"),
        Stmt::ImprovDecl { kind, voices, .. } => {
            format!("improv {kind} on {}", voices.join(", "))
        }
        Stmt::LensDecl { name, .. } => format!("lens {name}"),
        Stmt::LetDecl { name, .. } => format!("let {name}"),
        Stmt::ImportDecl { source, .. } => format!("import {source}"),
        Stmt::ExportDecl { names } => format!("export {}", names.join(", ")),
        Stmt::ModuleDecl { name, .. } => format!("module {name}"),
        Stmt::CueDecl { name, .. } => format!("cue '{name}'"),
        Stmt::OnCueDecl { name, .. } => format!("on cue '{name}'"),
        Stmt::ConstraintDecl { name, .. } => format!("constraint {name}"),
        Stmt::ZoomBlock { .. } => "zoom ...".to_owned(),
        Stmt::HookDecl { event, .. } => format!("hook {event}"),
        Stmt::AlbumDecl { name, .. } => format!("album {name}"),
        Stmt::MacroDecl { name, .. } => format!("macro {name}"),
        Stmt::ModDecl { name, .. } => format!("mod {name}"),
        Stmt::SendDecl { name, .. } => format!("send {name}"),
        Stmt::SceneDecl { name, .. } => format!("scene '{name}'"),
        Stmt::DeviceDecl { name, .. } => format!("device {name}"),
        Stmt::SurfaceDecl { name, .. } => format!("surface {name}"),
        Stmt::MappingDecl { surface, .. } => format!("mapping {surface}"),
        Stmt::RecordDecl { name, .. } => format!("record {name}"),
        Stmt::ParamMapping { host, param, .. } => format!("param {host}.{param}"),
    }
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
        let mut app = App::new();
        terminal.draw(|f| draw(f, f.area(), &mut app)).unwrap();
    }

    #[test]
    fn renders_without_panic_loaded() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        let _ = app.load_buffer("test", "voice v on drums = \"60 62 64 65\"\n");
        terminal.draw(|f| draw(f, f.area(), &mut app)).unwrap();
    }
}
