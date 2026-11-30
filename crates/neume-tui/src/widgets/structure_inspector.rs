//! Structural region, analysis, derivation, and realization inspector.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, Focus};
use crate::structure_view::StructurePane;
use crate::theme::Role;

/// Render the active structural projection page.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let theme = &app.theme;
    let border_style = if matches!(app.focus, Focus::Ast) {
        theme.style(Role::BorderActive)
    } else {
        theme.style(Role::BorderInactive)
    };
    let page = app.structure_view.pane();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(format!(" structure / {} ", page.label()))
        .title_style(theme.style(Role::Section));
    let lines = lines(app);
    let visible_rows = usize::from(area.height.saturating_sub(2)).max(1);
    let max_scroll = lines.len().saturating_sub(visible_rows);
    app.ast_scroll = app.ast_scroll.min(max_scroll);
    let scroll = u16::try_from(app.ast_scroll).unwrap_or(u16::MAX);
    frame.render_widget(Paragraph::new(lines).block(block).scroll((scroll, 0)), area);
}

fn lines(app: &App) -> Vec<Line<'static>> {
    let dim = app.theme.style(Role::ForegroundDim);
    let normal = app.theme.style(Role::Foreground);
    let active = app.theme.style(Role::Clock);
    match app.structure_view.pane() {
        StructurePane::Outline => unreachable!("the outline has its own widget"),
        StructurePane::Regions => {
            let tick = app.snapshot.effective_transport_tick();
            nonempty(
                app.structure_view
                    .regions()
                    .iter()
                    .map(|region| {
                        let is_active = region.is_active_at(tick);
                        Line::from(vec![
                            Span::styled(if is_active { "▶ " } else { "  " }, active),
                            Span::styled(short_id(&region.id), normal),
                            Span::styled(
                                format!(
                                    "  {:?}  {} entities / {} relations",
                                    region.support.kind(),
                                    region.entity_count,
                                    region.relation_count
                                ),
                                if is_active { active } else { dim },
                            ),
                        ])
                    })
                    .collect(),
                "(no structural regions)",
                dim,
            )
        }
        StructurePane::Analyses => nonempty(
            app.structure_view
                .analyses()
                .iter()
                .map(|analysis| {
                    let confidence = analysis
                        .confidence
                        .map_or_else(|| "not available".to_owned(), |(n, d)| format!("{n}/{d}"));
                    Line::from(vec![
                        Span::styled(format!("{} ", short_id(&analysis.id)), normal),
                        Span::styled(
                            format!(
                                "{} [{}]  {}  confidence {}",
                                analysis.kind,
                                analysis.frame,
                                status_label(analysis.status),
                                confidence
                            ),
                            dim,
                        ),
                    ])
                })
                .collect(),
            "(no contextual analyses)",
            dim,
        ),
        StructurePane::Derivation => nonempty(
            app.structure_view
                .derivation()
                .iter()
                .enumerate()
                .map(|(index, step)| {
                    Line::from(vec![
                        Span::styled(
                            format!("{:>2}. {} ", index + 1, short_id(&step.step_id)),
                            normal,
                        ),
                        Span::styled(
                            format!(
                                "{}  {} → {}  {}→{} entities",
                                step.package,
                                step.source_sort,
                                step.target_sort,
                                step.input_count,
                                step.output_count
                            ),
                            dim,
                        ),
                    ])
                })
                .collect(),
            "(no realization derivation)",
            dim,
        ),
        StructurePane::Realization => {
            let candidates = app.realization_editor.candidates();
            if candidates.is_empty() {
                app.structure_view.realization().map_or_else(
                    || vec![Line::from(Span::styled("(no concrete realization)", dim))],
                    |result| {
                        vec![
                            Line::from(vec![
                                Span::styled("result  ", dim),
                                Span::styled(short_id(&result.id), normal),
                            ]),
                            Line::from(vec![
                                Span::styled("diagram ", dim),
                                Span::styled(short_id(&result.diagram_id), normal),
                            ]),
                            Line::from(Span::styled(
                                format!(
                                    "{} entities / {} assignments  ·  exact cost {}/{}",
                                    result.entity_count,
                                    result.assignment_count,
                                    result.cost.0,
                                    result.cost.1
                                ),
                                normal,
                            )),
                            Line::from(Span::styled(
                                format!("{} · {}", result.package, result.operation),
                                dim,
                            )),
                        ]
                    },
                )
            } else {
                let selected = app.realization_editor.selected();
                let auditioning = app.realization_editor.auditioning_rank();
                let mut rows = Vec::new();
                if let Some(frozen_prefix) = app.realization_editor.frozen_prefix() {
                    rows.push(Line::from(Span::styled(
                        format!("committed prefix: {frozen_prefix} position(s)"),
                        dim,
                    )));
                }
                rows.extend(candidates.iter().enumerate().map(|(index, candidate)| {
                    let quantity = candidate.local_total().quantity();
                    let result = candidate.candidate();
                    let provenance = result.correspondence().provenance();
                    let marker = if auditioning == Some(candidate.rank()) {
                        "♪"
                    } else if index == selected {
                        "▶"
                    } else {
                        " "
                    };
                    Line::from(vec![
                        Span::styled(format!("{marker} #{:<2} ", candidate.rank()), active),
                        Span::styled(short_id(&result.concrete().id()), normal),
                        Span::styled(
                            format!(
                                "  cost {}/{}  {}@{} · {}",
                                quantity.numerator(),
                                quantity.denominator(),
                                provenance.package().key(),
                                provenance.package().version(),
                                provenance.operation().as_str()
                            ),
                            dim,
                        ),
                    ])
                }));
                rows.push(Line::from(Span::styled(
                    format!(
                        "{} provenance-bearing manual anchor(s)",
                        app.realization_editor.manual_anchors().len()
                    ),
                    dim,
                )));
                for anchor in app.realization_editor.manual_anchors() {
                    rows.push(Line::from(Span::styled(
                        format!(
                            "  anchor position={} {} -> {} via {}@{}",
                            anchor.position(),
                            short_id(&anchor.constraint().abstract_entity()),
                            short_id(&anchor.constraint().concrete_entity()),
                            anchor.provenance().package().key(),
                            anchor.provenance().package().version()
                        ),
                        dim,
                    )));
                }
                for rejected in app.realization_editor.rejected_candidates() {
                    let reasons = rejected
                        .violations()
                        .iter()
                        .map(|violation| violation.constraint().as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    rows.push(Line::from(Span::styled(
                        format!(
                            "  rejected request={} reasons={}",
                            short_id(&rejected.request_id()),
                            reasons
                        ),
                        dim,
                    )));
                }
                rows
            }
        }
    }
}

fn nonempty(
    lines: Vec<Line<'static>>,
    empty: &'static str,
    style: ratatui::style::Style,
) -> Vec<Line<'static>> {
    if lines.is_empty() {
        vec![Line::from(Span::styled(empty, style))]
    } else {
        lines
    }
}

fn status_label(status: neume_structure::AnalysisStatus) -> &'static str {
    match status {
        neume_structure::AnalysisStatus::Descriptive => "descriptive",
        neume_structure::AnalysisStatus::Prescriptive => "prescriptive",
        neume_structure::AnalysisStatus::Generated => "generated",
    }
}

fn short_id(id: &impl ToString) -> String {
    let text = id.to_string();
    text.rsplit_once(':')
        .map_or(text.clone(), |(prefix, digest)| {
            let suffix = &digest[digest.len().saturating_sub(10)..];
            format!("{prefix}:…{suffix}")
        })
}
