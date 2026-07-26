//! Transform-chain inline diagram for the selected voice.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use neume_dsl::ast::{Expr, Stmt};

use crate::app::{App, Focus};
use crate::theme::Role;

/// Render the transform chain.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let focused = matches!(app.focus, Focus::TransformChain);
    let border_style = if focused {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(" transform chain ")
        .title_style(theme.style(Role::Transform));

    let voice_idx = app
        .snapshot
        .session
        .as_ref()
        .map_or(0, |s| app.improv.cursor_track(s.track_count()));
    let voice = app
        .snapshot
        .session
        .as_ref()
        .and_then(|s| s.tracks.get(voice_idx))
        .map(|t| t.name.clone());

    let chain = voice
        .as_deref()
        .and_then(|n| transform_chain_for(app, n))
        .unwrap_or_default();

    let line: Line<'static> = if chain.is_empty() {
        Line::from(Span::styled(
            voice.as_ref().map_or_else(
                || " (no voice under cursor) ".to_owned(),
                |n| format!(" {n}: (no transform chain) "),
            ),
            theme.style(Role::ForegroundDim),
        ))
    } else {
        let mut spans = vec![Span::styled(
            format!(" {} ", voice.clone().unwrap_or_default()),
            theme.style(Role::Voice),
        )];
        for (i, stage) in chain.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(" |> ", theme.style(Role::ForegroundDim)));
            }
            spans.push(Span::styled(stage.clone(), theme.style(Role::Transform)));
        }
        Line::from(spans)
    };
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn transform_chain_for(app: &App, voice: &str) -> Option<Vec<String>> {
    let prog = app.snapshot.program.as_ref()?;
    for stmt in &prog.statements {
        if let Stmt::VoiceDecl { name, body, .. } = stmt {
            if name == voice {
                return Some(unparse_pipe(body));
            }
        }
    }
    None
}

fn unparse_pipe(expr: &Expr) -> Vec<String> {
    let mut out = Vec::new();
    collect_pipe(expr, &mut out);
    out
}

fn collect_pipe(expr: &Expr, out: &mut Vec<String>) {
    if let Expr::Pipe { left, right, .. } = expr {
        collect_pipe(left, out);
        collect_pipe(right, out);
    } else {
        out.push(short_unparse(expr));
    }
}

fn short_unparse(expr: &Expr) -> String {
    match expr {
        Expr::StringLit { value } => format!("\"{value}\""),
        Expr::MiniString { source } => format!("\"{source}\""),
        Expr::Identifier { name, .. } => name.clone(),
        Expr::Call { func, args, .. } => {
            let argv: Vec<String> = args.iter().map(short_unparse).collect();
            format!("{}({})", func, argv.join(", "))
        }
        _ => "...".to_owned(),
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
