//! Ableton-style VST3 / CLAP effect picker.
//!
//! Opened from any mode with `Ctrl-E`, this modal browses every
//! installed VST3 and CLAP plugin classified as an effect (or both),
//! grouped into a three-level tree:
//!
//! ```text
//! vendor
//!   subcategory
//!     plugin
//! ```
//!
//! The subcategory level uses the first entry of
//! [`neume_rt::discovery::PluginDescriptor::subcategories`]. Plugins
//! that advertise no subcategory land under the literal "Uncategorized"
//! bucket so they remain reachable.
//!
//! Selection inserts (or amends) a `send` declaration in the source
//! editor:
//!
//! - When the cursor sits on a line that already starts with `send`,
//!   the existing line is **replaced** with a new chain referencing the
//!   selected plugin. The grammar's `_effect_chain` rule
//!   (`crates/neume-grammar/grammar.js`) currently takes a single slot
//!   and has no chain operator, so amending an existing send means
//!   overwriting the slot. The status message in [`InsertOutcome`]
//!   reports this.
//! - Otherwise a brand-new `send <name> : <kind> path='<path>'
//!   plugin='<class_id>'` line is inserted on its own row beneath the
//!   cursor, using a uniquified slug derived from the plugin name.
//!
//! The picker reads plugins from an [`App`]-level cache so a fresh
//! scan doesn't run every time it opens. The cache is populated lazily
//! by [`App::ensure_plugin_cache`].

use std::collections::BTreeMap;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use neume_rt::discovery::{PluginCategory, PluginDescriptor, PluginFormat};

use crate::app::App;
use crate::theme::{Role, Theme};

/// Sentinel used when a plugin descriptor has no subcategory chain.
pub const UNCATEGORIZED: &str = "Uncategorized";

/// Modal state for the effect picker.
#[derive(Debug, Default)]
pub struct EffectPickerState {
    /// `true` while the modal is open.
    pub open: bool,
    /// Current filter substring (case-insensitive contains match).
    pub filter: String,
    /// `true` while the filter input owns key input.
    pub filter_editing: bool,
    /// Cursor index into the *visible* flattened-row list.
    pub cursor: usize,
    /// Vendor names the user has explicitly collapsed. Vendors not in
    /// this set are expanded by default so the tree is immediately
    /// browseable.
    pub collapsed_vendors: std::collections::BTreeSet<String>,
    /// Vendor+subcategory pairs the user has explicitly collapsed.
    pub collapsed_subs: std::collections::BTreeSet<(String, String)>,
}

impl EffectPickerState {
    /// Reset the modal back to its closed default state.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Outcome of inserting a selected effect into the source buffer.
#[derive(Debug, PartialEq, Eq)]
pub enum InsertOutcome {
    /// A new `send` declaration was inserted on its own row.
    Inserted {
        /// Final send name written into the buffer.
        name: String,
        /// 0-based row the new declaration was placed on.
        row: usize,
    },
    /// The cursor was on an existing `send` line; that line was
    /// replaced with the new chain. Reported separately so the UI can
    /// surface the "send chains are single-slot in this grammar" hint.
    Replaced {
        /// Send name kept from the original declaration (or
        /// regenerated if the original was unparseable).
        name: String,
        /// 0-based row that was rewritten.
        row: usize,
    },
}

/// One flattened tree row, in the order the picker renders it. Used by
/// rendering and selection logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// `▶ Vendor` or `▼ Vendor` header.
    Vendor {
        /// Vendor name.
        name: String,
        /// `true` when the vendor is expanded.
        expanded: bool,
    },
    /// `▶ Subcategory` or `▼ Subcategory` header, nested under a vendor.
    Subcategory {
        /// Owning vendor.
        vendor: String,
        /// Subcategory name (first entry of the descriptor's
        /// subcategory chain, or [`UNCATEGORIZED`]).
        name: String,
        /// `true` when the subcategory is expanded.
        expanded: bool,
    },
    /// A plugin leaf. The index points into the filtered plugin list
    /// the picker holds, so selection can recover the descriptor.
    Plugin {
        /// Owning vendor.
        vendor: String,
        /// Subcategory bucket name.
        sub: String,
        /// Index into the filtered descriptor list.
        plugin_index: usize,
        /// Plugin display name (cached for rendering).
        name: String,
        /// Plugin format, displayed at the end of the leaf row.
        format: PluginFormat,
    },
}

/// Filter `plugins` to descriptors that should appear in the effect
/// picker. Drops anything not classified as [`PluginCategory::Effect`]
/// or [`PluginCategory::Both`] so the user never sees instruments
/// listed under "effects".
#[must_use]
pub fn effect_descriptors(plugins: &[PluginDescriptor]) -> Vec<PluginDescriptor> {
    plugins
        .iter()
        .filter(|p| matches!(p.category, PluginCategory::Effect | PluginCategory::Both))
        .cloned()
        .collect()
}

/// Apply the case-insensitive `filter` substring to a list of effect
/// descriptors. Matches against vendor, name, and subcategory chain so
/// a user can type "reverb" or "fabfilter" and narrow the tree.
#[must_use]
pub fn apply_filter(effects: &[PluginDescriptor], filter: &str) -> Vec<PluginDescriptor> {
    let needle = filter.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return effects.to_vec();
    }
    effects
        .iter()
        .filter(|p| {
            let mut hay = String::new();
            hay.push_str(&p.name);
            hay.push('\n');
            hay.push_str(&p.vendor);
            for s in &p.subcategories {
                hay.push('\n');
                hay.push_str(s);
            }
            hay.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// Build the flattened row list for `effects`, honouring the user's
/// expand / collapse choices in `state`. Vendors and subcategories are
/// sorted case-insensitively for a stable, browsable ordering.
#[must_use]
pub fn flatten_tree(effects: &[PluginDescriptor], state: &EffectPickerState) -> Vec<Row> {
    let mut by_vendor: BTreeMap<String, BTreeMap<String, Vec<usize>>> = BTreeMap::new();
    for (idx, p) in effects.iter().enumerate() {
        let vendor = if p.vendor.is_empty() {
            UNCATEGORIZED.to_owned()
        } else {
            p.vendor.clone()
        };
        let sub = p
            .subcategories
            .first()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| UNCATEGORIZED.to_owned());
        by_vendor
            .entry(vendor)
            .or_default()
            .entry(sub)
            .or_default()
            .push(idx);
    }
    let force_expand = !state.filter.trim().is_empty();
    let mut rows = Vec::new();
    for (vendor, subs) in by_vendor {
        let vendor_expanded = force_expand || !state.collapsed_vendors.contains(&vendor);
        rows.push(Row::Vendor {
            name: vendor.clone(),
            expanded: vendor_expanded,
        });
        if !vendor_expanded {
            continue;
        }
        for (sub, plugin_indices) in subs {
            let key = (vendor.clone(), sub.clone());
            let sub_expanded = force_expand || !state.collapsed_subs.contains(&key);
            rows.push(Row::Subcategory {
                vendor: vendor.clone(),
                name: sub.clone(),
                expanded: sub_expanded,
            });
            if !sub_expanded {
                continue;
            }
            let mut leaves: Vec<usize> = plugin_indices;
            leaves.sort_by(|a, b| {
                effects[*a]
                    .name
                    .to_ascii_lowercase()
                    .cmp(&effects[*b].name.to_ascii_lowercase())
            });
            for idx in leaves {
                rows.push(Row::Plugin {
                    vendor: vendor.clone(),
                    sub: sub.clone(),
                    plugin_index: idx,
                    name: effects[idx].name.clone(),
                    format: effects[idx].format,
                });
            }
        }
    }
    rows
}

/// Lowercase, non-alphanumerics to `_`, collapse runs of underscores,
/// trim leading / trailing underscores. Identical naming rule to the
/// instrument picker's bus deriver so the two pickers feel uniform.
#[must_use]
pub fn slugify(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("fx");
    }
    out
}

/// Pick a send name based on `descriptor.name` that doesn't collide
/// with any send already declared in `existing_source`. Adds a numeric
/// suffix (`_2`, `_3`, ...) as needed.
#[must_use]
pub fn unique_send_name(descriptor: &PluginDescriptor, existing_source: &str) -> String {
    let base = slugify(&descriptor.name);
    let taken: std::collections::HashSet<String> = existing_source
        .lines()
        .filter_map(parse_send_name)
        .collect();
    if !taken.contains(&base) {
        return base;
    }
    let mut i = 2usize;
    loop {
        let candidate = format!("{base}_{i}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        i += 1;
    }
}

/// Pull the name out of a `send <name> : ...` line, or `None` when the
/// line is something else. Tolerates leading whitespace; matches the
/// grammar's surface form.
fn parse_send_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("send")?;
    // Require a whitespace separator after `send` so we don't match
    // identifiers like `send_foo`.
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    // Name runs up to the first whitespace or colon.
    let end = rest
        .find(|c: char| c.is_whitespace() || c == ':')
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    Some(rest[..end].to_owned())
}

/// Format the DSL line the picker emits for `descriptor` using
/// `send_name`. Quotes the path / class id with single quotes to match
/// the existing example files; escapes any embedded single quotes by
/// doubling them up so the line remains parseable.
#[must_use]
pub fn render_send_line(send_name: &str, descriptor: &PluginDescriptor) -> String {
    let kind = match descriptor.format {
        PluginFormat::Vst3 => "vst3",
        PluginFormat::Clap => "clap",
    };
    let path = descriptor.path.display().to_string();
    format!(
        "send {send_name} : {kind} path='{path}' plugin='{plugin}'",
        path = escape_single_quotes(&path),
        plugin = escape_single_quotes(&descriptor.class_id),
    )
}

fn escape_single_quotes(s: &str) -> String {
    s.replace('\'', "''")
}

/// Insert (or replace) the appropriate `send` line into `source` given
/// the current cursor row. `source` is mutated in place; the return
/// value reports which mode fired and which row was touched.
pub fn insert_into_source(
    source: &mut String,
    cursor_row: usize,
    descriptor: &PluginDescriptor,
) -> InsertOutcome {
    let mut lines: Vec<String> = if source.is_empty() {
        Vec::new()
    } else {
        source.split('\n').map(str::to_owned).collect()
    };
    let on_send = lines
        .get(cursor_row)
        .is_some_and(|l| parse_send_name(l).is_some());
    if on_send {
        // Reuse the original send's name; fall back to a unique name
        // derived from the descriptor if for some reason we can't.
        let original = lines
            .get(cursor_row)
            .and_then(|l| parse_send_name(l))
            .unwrap_or_else(|| unique_send_name(descriptor, source));
        let new_line = render_send_line(&original, descriptor);
        lines[cursor_row] = new_line;
        *source = lines.join("\n");
        return InsertOutcome::Replaced {
            name: original,
            row: cursor_row,
        };
    }
    let name = unique_send_name(descriptor, source);
    let new_line = render_send_line(&name, descriptor);
    let insert_row = (cursor_row + 1).min(lines.len());
    lines.insert(insert_row, new_line);
    *source = lines.join("\n");
    InsertOutcome::Inserted {
        name,
        row: insert_row,
    }
}

/// Draw the modal overlay over `area` if the picker is open. No-op
/// when [`EffectPickerState::open`] is `false`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let state = &app.effect_picker;
    if !state.open {
        return;
    }
    let theme = &app.theme;
    let inner = centred(area, 0.7, 0.8);
    frame.render_widget(Clear, inner);
    frame.render_widget(Block::default().style(theme.style(Role::Panel)), inner);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" Insert Effect ")
        .title_style(theme.style(Role::Section));
    let body_area = block.inner(inner);
    frame.render_widget(block, inner);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(body_area);

    let filter_caret = if state.filter_editing { "_" } else { "" };
    let filter_line = Line::from(vec![
        Span::styled("Filter: ", theme.style(Role::Section)),
        Span::styled(
            format!(
                "[{filter}{caret}]",
                filter = state.filter,
                caret = filter_caret
            ),
            theme.style(Role::Foreground),
        ),
    ]);
    frame.render_widget(Paragraph::new(filter_line), chunks[0]);

    let effects = effect_descriptors(&app.plugin_cache);
    let filtered = apply_filter(&effects, &state.filter);
    let rows = flatten_tree(&filtered, state);

    let row_lines: Vec<Line<'static>> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| render_row(row, theme, i == state.cursor))
        .collect();
    let body = Paragraph::new(row_lines);
    let visible_rows = chunks[2].height.max(1) as usize;
    let scroll = state.cursor.saturating_sub(visible_rows.saturating_sub(1));
    frame.render_widget(
        body.scroll((u16::try_from(scroll).unwrap_or(u16::MAX), 0)),
        chunks[2],
    );

    let footer = Line::from(vec![Span::styled(
        "  Enter: insert  -  Tab: expand  -  /: filter  -  Esc: cancel  ",
        theme.style(Role::Section),
    )]);
    frame.render_widget(Paragraph::new(footer), chunks[3]);
}

fn render_row(row: &Row, theme: &Theme, selected: bool) -> Line<'static> {
    let base = theme.style(Role::Foreground);
    let highlight = if selected {
        base.add_modifier(Modifier::REVERSED)
    } else {
        base
    };
    match row {
        Row::Vendor { name, expanded } => {
            let glyph = if *expanded { "▼" } else { "▶" };
            Line::from(Span::styled(format!("{glyph} {name}"), highlight))
        }
        Row::Subcategory { name, expanded, .. } => {
            let glyph = if *expanded { "▼" } else { "▶" };
            Line::from(Span::styled(format!("  {glyph} {name}"), highlight))
        }
        Row::Plugin { name, format, .. } => {
            let kind = match format {
                PluginFormat::Vst3 => "VST3",
                PluginFormat::Clap => "CLAP",
            };
            Line::from(vec![
                Span::styled(format!("    • {name:<30}"), highlight),
                Span::styled(format!(" {kind}"), apply_dim(highlight)),
            ])
        }
    }
}

fn apply_dim(style: Style) -> Style {
    style.add_modifier(Modifier::DIM)
}

fn centred(outer: Rect, w_ratio: f32, h_ratio: f32) -> Rect {
    let w = (f32::from(outer.width) * w_ratio).round() as u16;
    let h = (f32::from(outer.height) * h_ratio).round() as u16;
    let x = outer.x + outer.width.saturating_sub(w) / 2;
    let y = outer.y + outer.height.saturating_sub(h) / 2;
    Rect {
        x,
        y,
        width: w,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fx(name: &str, vendor: &str, subs: &[&str], format: PluginFormat) -> PluginDescriptor {
        PluginDescriptor {
            path: PathBuf::from(format!("/plugins/{name}")),
            format,
            class_id: format!("ID_{name}"),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: String::new(),
            category: PluginCategory::Effect,
            subcategories: subs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn instr(name: &str, vendor: &str) -> PluginDescriptor {
        PluginDescriptor {
            path: PathBuf::from(format!("/plugins/{name}")),
            format: PluginFormat::Vst3,
            class_id: format!("ID_{name}"),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: String::new(),
            category: PluginCategory::Instrument,
            subcategories: vec!["Instrument".to_owned(), "Synth".to_owned()],
        }
    }

    #[test]
    fn effect_descriptors_drops_pure_instruments() {
        let plugins = vec![
            fx(
                "ValhallaVintageVerb",
                "Valhalla DSP",
                &["Fx", "Reverb"],
                PluginFormat::Vst3,
            ),
            instr("Prophet 5 V", "Arturia"),
            fx("Pro-Q 3", "FabFilter", &["Fx", "EQ"], PluginFormat::Vst3),
            PluginDescriptor {
                category: PluginCategory::Both,
                ..fx(
                    "MultiTool",
                    "Native Instruments",
                    &["Fx", "Dynamics"],
                    PluginFormat::Clap,
                )
            },
        ];
        let effects = effect_descriptors(&plugins);
        let names: Vec<_> = effects.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["ValhallaVintageVerb", "Pro-Q 3", "MultiTool"]);
    }

    #[test]
    fn filter_narrows_visible_leaves() {
        let effects = vec![
            fx(
                "ValhallaVintageVerb",
                "Valhalla DSP",
                &["Reverb"],
                PluginFormat::Vst3,
            ),
            fx("Pro-Q 3", "FabFilter", &["EQ"], PluginFormat::Vst3),
            fx("Pro-R 2", "FabFilter", &["Reverb"], PluginFormat::Vst3),
        ];
        let filtered = apply_filter(&effects, "reverb");
        let names: Vec<_> = filtered.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["ValhallaVintageVerb", "Pro-R 2"]);

        let filtered_vendor = apply_filter(&effects, "FabFilter");
        let names_vendor: Vec<_> = filtered_vendor.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names_vendor, vec!["Pro-Q 3", "Pro-R 2"]);
    }

    #[test]
    fn flatten_groups_by_vendor_then_subcategory() {
        let effects = vec![
            fx(
                "ValhallaVintageVerb",
                "Valhalla DSP",
                &["Reverb"],
                PluginFormat::Vst3,
            ),
            fx("Pro-Q 3", "FabFilter", &["EQ"], PluginFormat::Vst3),
            fx("Pro-R 2", "FabFilter", &["Reverb"], PluginFormat::Vst3),
        ];
        let state = EffectPickerState::default();
        let rows = flatten_tree(&effects, &state);
        // FabFilter sorts before Valhalla DSP.
        assert!(matches!(&rows[0], Row::Vendor { name, .. } if name == "FabFilter"));
        // Subcategories sort alphabetically within a vendor.
        assert!(matches!(&rows[1], Row::Subcategory { name, .. } if name == "EQ"));
        assert!(matches!(&rows[2], Row::Plugin { name, .. } if name == "Pro-Q 3"));
        assert!(matches!(&rows[3], Row::Subcategory { name, .. } if name == "Reverb"));
        assert!(matches!(&rows[4], Row::Plugin { name, .. } if name == "Pro-R 2"));
        assert!(matches!(&rows[5], Row::Vendor { name, .. } if name == "Valhalla DSP"));
        assert!(matches!(&rows[6], Row::Subcategory { name, .. } if name == "Reverb"));
        assert!(matches!(&rows[7], Row::Plugin { name, .. } if name == "ValhallaVintageVerb"));
    }

    #[test]
    fn collapsed_vendor_hides_children() {
        let effects = vec![fx("Pro-Q 3", "FabFilter", &["EQ"], PluginFormat::Vst3)];
        let mut state = EffectPickerState::default();
        state.collapsed_vendors.insert("FabFilter".to_owned());
        let rows = flatten_tree(&effects, &state);
        assert_eq!(rows.len(), 1);
        assert!(matches!(
            &rows[0],
            Row::Vendor {
                expanded: false,
                ..
            }
        ));
    }

    #[test]
    fn slugify_normalises_names() {
        assert_eq!(slugify("ValhallaVintageVerb"), "valhallavintageverb");
        assert_eq!(slugify("Pro-Q 3"), "pro_q_3");
        assert_eq!(slugify("  ??!  "), "fx");
    }

    #[test]
    fn unique_send_name_avoids_existing_sends() {
        let desc = fx("Reverb", "Acme", &["Reverb"], PluginFormat::Vst3);
        let src = "send reverb : vst3 path='a' plugin='b'\n";
        assert_eq!(unique_send_name(&desc, src), "reverb_2");
        let src2 = "voice v on drums = \"60\"\n";
        assert_eq!(unique_send_name(&desc, src2), "reverb");
        let src3 =
            "send reverb : vst3 path='a' plugin='b'\nsend reverb_2 : vst3 path='c' plugin='d'\n";
        assert_eq!(unique_send_name(&desc, src3), "reverb_3");
    }

    #[test]
    fn parse_send_name_handles_indent_and_colon() {
        assert_eq!(parse_send_name("send foo : vst3 x"), Some("foo".to_owned()));
        assert_eq!(parse_send_name("  send bar:vst3 x"), Some("bar".to_owned()));
        assert_eq!(parse_send_name("send"), None);
        assert_eq!(parse_send_name("send_helper x"), None);
        assert_eq!(parse_send_name("voice v on drums = \"60\""), None);
    }

    #[test]
    fn insert_new_send_when_cursor_not_in_send() {
        let desc = fx(
            "ValhallaVintageVerb",
            "Valhalla DSP",
            &["Reverb"],
            PluginFormat::Vst3,
        );
        let mut src = "voice v on drums = \"60\"\n".to_owned();
        let outcome = insert_into_source(&mut src, 0, &desc);
        match outcome {
            InsertOutcome::Inserted { name, row } => {
                assert_eq!(name, "valhallavintageverb");
                assert_eq!(row, 1);
            }
            InsertOutcome::Replaced { .. } => panic!("expected Inserted, got Replaced"),
        }
        assert!(
            src.contains("send valhallavintageverb : vst3 path='/plugins/ValhallaVintageVerb' plugin='ID_ValhallaVintageVerb'"),
            "got: {src}"
        );
    }

    #[test]
    fn replace_existing_send_keeps_original_name() {
        let desc = fx("Pro-Q 3", "FabFilter", &["EQ"], PluginFormat::Vst3);
        let mut src = "send tone : vst3 path='old' plugin='old-id'\n".to_owned();
        let outcome = insert_into_source(&mut src, 0, &desc);
        match outcome {
            InsertOutcome::Replaced { name, row } => {
                assert_eq!(name, "tone");
                assert_eq!(row, 0);
            }
            InsertOutcome::Inserted { .. } => panic!("expected Replaced, got Inserted"),
        }
        assert_eq!(
            src,
            "send tone : vst3 path='/plugins/Pro-Q 3' plugin='ID_Pro-Q 3'\n"
        );
    }

    #[test]
    fn render_send_line_uses_clap_kind_for_clap_descriptors() {
        let desc = fx(
            "Surge XT",
            "Surge Synth Team",
            &["Effect"],
            PluginFormat::Clap,
        );
        let line = render_send_line("fx", &desc);
        assert!(line.starts_with("send fx : clap path='/plugins/Surge XT' plugin='ID_Surge XT'"));
    }

    #[test]
    fn escape_single_quotes_doubles_them() {
        let desc = PluginDescriptor {
            path: PathBuf::from("/it's/here"),
            format: PluginFormat::Vst3,
            class_id: "weird'id".to_owned(),
            name: "Quoted".to_owned(),
            vendor: "Acme".to_owned(),
            version: String::new(),
            category: PluginCategory::Effect,
            subcategories: vec!["Fx".to_owned()],
        };
        let line = render_send_line("q", &desc);
        assert!(line.contains("path='/it''s/here'"));
        assert!(line.contains("plugin='weird''id'"));
    }

    #[test]
    fn smoke_render_against_test_backend() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.plugin_cache = vec![
            fx(
                "ValhallaVintageVerb",
                "Valhalla DSP",
                &["Reverb"],
                PluginFormat::Vst3,
            ),
            fx("Pro-Q 3", "FabFilter", &["EQ"], PluginFormat::Vst3),
        ];
        app.effect_picker.open = true;
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                text.push_str(buf[(x, y)].symbol());
            }
            text.push('\n');
        }
        assert!(text.contains("Insert Effect"), "title missing\n{text}");
        assert!(text.contains("Filter:"), "filter row missing\n{text}");
        assert!(text.contains("FabFilter"), "vendor missing\n{text}");
        assert!(text.contains("ValhallaVintageVerb"), "leaf missing\n{text}");
    }
}
