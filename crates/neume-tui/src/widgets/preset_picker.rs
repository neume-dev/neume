//! Ableton-style preset picker.
//!
//! Modal overlay opened by Ctrl-Alt-P (a.k.a. Ctrl-Shift-P on terminals
//! that surface the chord). Shows every `.vstpreset` file whose embedded
//! class id matches the plugin class id of the bus the source cursor is
//! currently inside, grouped by category path:
//!
//! ```text
//! ┌─ Insert Preset for `prophet_soprano` (Prophet-5 V) ──────────┐
//! │ Filter: [____________________]                               │
//! │                                                              │
//! │ ▼ Arturia                                                    │
//! │   ▼ Prophet-5 V                                              │
//! │     • angle-basin-lead-core           lead-core.vstpreset    │
//! │   ▸ Other                                                    │
//! │ ▶ Surge Synth Team                                           │
//! └──────────────────────────────────────────────────────────────┘
//!   Enter: insert  •  Esc: cancel  •  /: filter
//! ```
//!
//! Selecting a preset rewrites the bus declaration in the source buffer
//! to append `preset '<path>'` (or replace the existing clause).
//!
//! Bus-at-cursor detection uses a robust text-search fallback because
//! the typed AST does not carry tree-sitter spans yet: the picker scans
//! the buffer for `bus <ident>` declaration prefixes and walks
//! continuation lines until the next top-level declaration, matching
//! the bus the cursor sits inside (or the nearest preceding one if the
//! cursor is on the bus's own header line).

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use neume_rt::discovery::{PluginDescriptor, PresetDescriptor};

use crate::theme::{Role, Theme};

/// Internal tree node used by [`PresetPicker::visible_rows`] to fold
/// preset paths into a sorted hierarchy.
#[derive(Default)]
struct CategoryNode {
    children: std::collections::BTreeMap<String, CategoryNode>,
    presets: Vec<usize>,
}

fn walk_category_tree(
    node: &CategoryNode,
    prefix: &mut Vec<String>,
    depth: usize,
    expanded: &std::collections::BTreeSet<String>,
    force_open: bool,
    out: &mut Vec<PickerRow>,
) {
    for (name, child) in &node.children {
        prefix.push(name.clone());
        let key = prefix.join("/");
        let open = force_open || expanded.contains(&key);
        out.push(PickerRow::Category {
            depth,
            label: name.clone(),
            key: key.clone(),
            open,
        });
        if open {
            walk_category_tree(child, prefix, depth + 1, expanded, force_open, out);
        }
        prefix.pop();
    }
    let mut leaves = node.presets.clone();
    leaves.sort_unstable();
    for idx in leaves {
        out.push(PickerRow::Preset { depth, index: idx });
    }
}

/// Modal preset-picker state. Built afresh each time the modal opens
/// and dropped on close.
#[derive(Clone, Debug)]
pub struct PresetPicker {
    /// Bus name the rewrite will target.
    pub bus_name: String,
    /// 0-based row of the bus declaration's first line.
    pub bus_row: usize,
    /// Plugin display name + vendor for the title bar. `None` when the
    /// plugin id did not resolve against the discovery cache (e.g. the
    /// user typed a raw TUID and discovery returned no entry).
    pub plugin_label: Option<String>,
    /// Class id (32-char upper-case hex for VST3) used to filter
    /// presets.
    pub class_id_hex: String,
    /// All presets matching the class id, in discovery order.
    pub presets: Vec<PresetDescriptor>,
    /// Current filter substring (case-insensitive).
    pub filter: String,
    /// Index into the *visible* flat list, of the selected row.
    pub cursor: usize,
    /// Set of expanded category nodes (joined by '/' from the root).
    pub expanded: std::collections::BTreeSet<String>,
    /// `true` when keystrokes go into the filter input rather than the
    /// tree.
    pub filtering: bool,
}

/// One row in the rendered tree.
#[derive(Clone, Debug)]
pub enum PickerRow {
    /// A category folder (offset path components form the key).
    Category {
        /// Display depth (0-based).
        depth: usize,
        /// Last path component shown to the user.
        label: String,
        /// Full key into the `expanded` set.
        key: String,
        /// `true` when the folder is open.
        open: bool,
    },
    /// A preset file leaf.
    Preset {
        /// Display depth (0-based).
        depth: usize,
        /// Index into `presets`.
        index: usize,
    },
}

impl PresetPicker {
    /// Build a picker; auto-expands the top level so the user sees
    /// vendors immediately. Empty `presets` is valid: the body shows
    /// a "no presets" hint.
    #[must_use]
    pub fn new(
        bus_name: String,
        bus_row: usize,
        plugin_label: Option<String>,
        class_id_hex: String,
        presets: Vec<PresetDescriptor>,
    ) -> Self {
        let mut expanded = std::collections::BTreeSet::new();
        // Auto-open every directory along each preset's path so the
        // user sees presets immediately on open. Each prefix slash
        // path (`Arturia`, `Arturia/Prophet-5 V`, …) is inserted as
        // its own expansion key; this matches the joined key the
        // walker tests against.
        for p in &presets {
            let mut prefix: Vec<String> = Vec::new();
            for comp in &p.category_path {
                prefix.push(comp.clone());
                expanded.insert(prefix.join("/"));
            }
        }
        Self {
            bus_name,
            bus_row,
            plugin_label,
            class_id_hex,
            presets,
            filter: String::new(),
            cursor: 0,
            expanded,
            filtering: false,
        }
    }

    /// Move cursor down one visible row.
    pub fn cursor_down(&mut self) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            self.cursor = 0;
            return;
        }
        self.cursor = (self.cursor + 1).min(rows.len() - 1);
    }

    /// Move cursor up one visible row.
    pub fn cursor_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Toggle the category folder under the cursor, or no-op on a
    /// preset row.
    pub fn toggle_under_cursor(&mut self) {
        let rows = self.visible_rows();
        let Some(row) = rows.get(self.cursor) else {
            return;
        };
        if let PickerRow::Category { key, open, .. } = row {
            if *open {
                self.expanded.remove(key);
            } else {
                self.expanded.insert(key.clone());
            }
        }
    }

    /// The preset under the cursor, if any.
    #[must_use]
    pub fn selected_preset(&self) -> Option<&PresetDescriptor> {
        let rows = self.visible_rows();
        match rows.get(self.cursor) {
            Some(PickerRow::Preset { index, .. }) => self.presets.get(*index),
            _ => None,
        }
    }

    /// Append a char to the filter (filter mode).
    pub fn filter_push(&mut self, c: char) {
        self.filter.push(c);
        self.cursor = 0;
    }

    /// Pop a char from the filter (filter mode).
    pub fn filter_pop(&mut self) {
        self.filter.pop();
        self.cursor = 0;
    }

    /// Returns the currently visible row list given the filter and
    /// expanded-set state. The shape is a depth-first walk of the
    /// category tree built lazily from `presets[*].category_path`.
    #[must_use]
    pub fn visible_rows(&self) -> Vec<PickerRow> {
        // Step 1: filter the presets by name + category path against
        // the current filter substring.
        let needle = self.filter.to_ascii_lowercase();
        let filter_match = |p: &PresetDescriptor| -> bool {
            if needle.is_empty() {
                return true;
            }
            if p.name.to_ascii_lowercase().contains(&needle) {
                return true;
            }
            p.category_path
                .iter()
                .any(|c| c.to_ascii_lowercase().contains(&needle))
        };
        let filtered: Vec<(usize, &PresetDescriptor)> = self
            .presets
            .iter()
            .enumerate()
            .filter(|(_, p)| filter_match(p))
            .collect();

        // Step 2: fold filtered presets into a category tree.
        let mut root = CategoryNode::default();
        for (idx, p) in &filtered {
            let mut cur = &mut root;
            for comp in &p.category_path {
                cur = cur.children.entry(comp.clone()).or_default();
            }
            cur.presets.push(*idx);
        }

        // Step 3: depth-first walk. When the filter is active, every
        // category is auto-expanded so the user sees results without
        // drilling.
        let force_open = !self.filter.is_empty();
        let mut out: Vec<PickerRow> = Vec::new();
        let mut prefix: Vec<String> = Vec::new();
        walk_category_tree(&root, &mut prefix, 0, &self.expanded, force_open, &mut out);
        out
    }
}

/// Resolve the plugin class-id hex (32-char upper-case) for a VST3
/// bus, given the bundle path and an optional plugin selector. The
/// selector matches against the discovery cache's `PluginDescriptor`s:
/// if the user typed a raw TUID it is normalised + returned directly;
/// otherwise we look for a descriptor whose `path` matches the bus's
/// path and whose `name` matches the selector (case-insensitive).
/// Returns `None` when the bundle is not in the cache and the selector
/// is not a TUID-shaped string.
#[must_use]
pub fn resolve_vst3_class_id(
    bundle_path: &str,
    plugin_selector: Option<&str>,
    cache: &[PluginDescriptor],
) -> Option<String> {
    let normalised = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_hexdigit)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    };
    // Selector is already a TUID-shaped string.
    if let Some(sel) = plugin_selector {
        let n = normalised(sel);
        if n.len() == 32 {
            return Some(n);
        }
    }
    // Look up the bundle in the cache.
    let bundle = Path::new(bundle_path);
    let matches: Vec<&PluginDescriptor> = cache.iter().filter(|d| d.path == bundle).collect();
    match (plugin_selector, matches.as_slice()) {
        // One class in the bundle and no selector: take it.
        (None, [only]) => Some(normalised(&only.class_id)),
        // No bundle entry at all.
        (_, []) => None,
        // Selector present: match by display name.
        (Some(sel), descriptors) => {
            let want = sel.to_ascii_lowercase();
            descriptors
                .iter()
                .find(|d| d.name.to_ascii_lowercase() == want)
                .map(|d| normalised(&d.class_id))
        }
        // Multiple classes, no selector: take the first deterministically.
        (None, descriptors) => descriptors.first().map(|d| normalised(&d.class_id)),
    }
}

/// Locate the bus declaration the source cursor sits inside (or the
/// nearest preceding one). Walks the buffer text rather than the AST
/// because tree-sitter ranges are not carried on `Stmt`s. Returns the
/// bus name and the row of the declaration's first line. Bus
/// declarations begin with whitespace + `bus ` + an identifier; we
/// consider a row "inside" a bus if the row is the bus header itself
/// or any continuation row up to the next top-level declaration.
#[must_use]
pub fn bus_at_cursor(lines: &[String], cursor_row: usize) -> Option<(String, usize)> {
    let top_level_starters = [
        "bus ",
        "voice ",
        "loop ",
        "section ",
        "scene ",
        "let ",
        "theory ",
        "macro ",
        "lens ",
        "kernel ",
        "import ",
        "module ",
        "mod ",
        "handler ",
        "improv ",
        "use ",
        "directive ",
        "match ",
        "do ",
        "at ",
        "zoom ",
    ];
    // Find the nearest preceding `bus` row.
    let mut bus_row: Option<usize> = None;
    let mut bus_name: Option<String> = None;
    for (i, line) in lines.iter().enumerate().take(cursor_row + 1) {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("bus ") {
            // Parse the identifier up to whitespace or punctuation.
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                bus_row = Some(i);
                bus_name = Some(name);
            }
        } else if i > bus_row.unwrap_or(usize::MAX) {
            // Walk continuation lines: a top-level declaration on any
            // row after the bus header closes the bus scope.
            let starts_decl = top_level_starters.iter().any(|s| trimmed.starts_with(s));
            if starts_decl {
                bus_row = None;
                bus_name = None;
            }
        }
    }
    match (bus_row, bus_name) {
        (Some(r), Some(n)) => Some((n, r)),
        _ => None,
    }
}

/// Append (or replace) a `preset '<path>'` clause on the bus
/// declaration that begins at `bus_row`. The clause is placed at the
/// end of the bus declaration's *last* line, which for the canonical
/// `bus name : vst3 'path' plugin 'name'` shape is the same line as
/// the header. Returns the rewritten line list. If `bus_row` is out
/// of range the input is returned unchanged.
#[must_use]
pub fn rewrite_bus_preset(lines: &[String], bus_row: usize, preset_path: &str) -> Vec<String> {
    let mut out: Vec<String> = lines.to_vec();
    let Some(line) = out.get_mut(bus_row) else {
        return out;
    };
    // Find the trailing `preset '...'` (with optional intervening
    // whitespace) and replace just that segment; otherwise append.
    if let Some(start) = find_preset_clause(line) {
        // Truncate from the `preset` keyword on, then re-emit the new
        // clause.
        let trimmed_end = line[..start].trim_end();
        let mut rebuilt = trimmed_end.to_owned();
        rebuilt.push(' ');
        rebuilt.push_str(&format!("preset '{preset_path}'"));
        *line = rebuilt;
    } else {
        let trimmed_end = line.trim_end();
        let mut rebuilt = trimmed_end.to_owned();
        rebuilt.push(' ');
        rebuilt.push_str(&format!("preset '{preset_path}'"));
        *line = rebuilt;
    }
    out
}

/// Locate the byte index where a `preset '...'` clause begins on
/// `line`, skipping `preset` occurrences inside an earlier quoted
/// string (e.g. a path that contains the substring). Returns `None`
/// when there is no preset clause.
fn find_preset_clause(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    let needle = b"preset";
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\'' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote && i + needle.len() <= bytes.len() && &bytes[i..i + needle.len()] == needle {
            // Word boundary checks: preceded by whitespace or start of
            // string, followed by whitespace or quote.
            let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
            let next_idx = i + needle.len();
            let next_ok = next_idx < bytes.len()
                && (bytes[next_idx].is_ascii_whitespace() || bytes[next_idx] == b'\'');
            if prev_ok && next_ok {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Render the picker over `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, picker: &PresetPicker, theme: &Theme) {
    let centred = centre(
        area,
        area.width.saturating_sub(8).min(96),
        area.height.saturating_sub(4).min(28),
    );
    frame.render_widget(Clear, centred);
    frame.render_widget(Block::default().style(theme.style(Role::Panel)), centred);
    let title_label = picker
        .plugin_label
        .clone()
        .unwrap_or_else(|| picker.class_id_hex.clone());
    let title = format!(
        " Insert Preset for `{}` ({}) ",
        picker.bus_name, title_label
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(title)
        .title_style(theme.style(Role::Section).add_modifier(Modifier::BOLD));
    let inner = block.inner(centred);
    frame.render_widget(block, centred);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // filter line
            Constraint::Min(3),    // tree body
            Constraint::Length(1), // footer
        ])
        .split(inner.inner(Margin {
            horizontal: 1,
            vertical: 0,
        }));

    // Filter line.
    let filter_style = if picker.filtering {
        theme
            .style(Role::Foreground)
            .add_modifier(Modifier::REVERSED)
    } else {
        theme.style(Role::ForegroundDim)
    };
    let filter_line = Line::from(vec![
        Span::styled("Filter: ", theme.style(Role::ForegroundDim)),
        Span::styled(format!("[{}]", picker.filter), filter_style),
    ]);
    frame.render_widget(Paragraph::new(filter_line), chunks[0]);

    // Tree body.
    let rows = picker.visible_rows();
    let body_height = chunks[1].height as usize;
    let scroll = scroll_for(picker.cursor, rows.len(), body_height);
    let mut body_lines: Vec<Line<'static>> = Vec::with_capacity(body_height);
    for (vi, row) in rows.iter().enumerate().skip(scroll).take(body_height) {
        let highlight = vi == picker.cursor;
        let style = if highlight {
            theme
                .style(Role::Foreground)
                .add_modifier(Modifier::REVERSED)
        } else {
            theme.style(Role::Foreground)
        };
        body_lines.push(render_row(row, &picker.presets, style, theme));
    }
    if rows.is_empty() {
        let hint = if picker.presets.is_empty() {
            "(no presets installed for this plugin)"
        } else {
            "(no matches; clear the filter to browse)"
        };
        body_lines.push(Line::from(Span::styled(
            hint.to_owned(),
            theme.style(Role::ForegroundDim),
        )));
    }
    frame.render_widget(Paragraph::new(body_lines), chunks[1]);

    // Footer.
    let footer = Line::from(Span::styled(
        "  Enter: insert  •  Esc: cancel  •  /: filter  •  Space: expand/collapse".to_owned(),
        theme.style(Role::ForegroundDim),
    ));
    frame.render_widget(Paragraph::new(footer), chunks[2]);
}

fn render_row(
    row: &PickerRow,
    presets: &[PresetDescriptor],
    style: Style,
    theme: &Theme,
) -> Line<'static> {
    match row {
        PickerRow::Category {
            depth, label, open, ..
        } => {
            let indent = "  ".repeat(*depth);
            let marker = if *open { "▼ " } else { "▶ " };
            Line::from(vec![Span::styled(
                format!("{indent}{marker}{label}"),
                style.add_modifier(Modifier::BOLD),
            )])
        }
        PickerRow::Preset { depth, index } => {
            let indent = "  ".repeat(*depth + 1);
            let Some(p) = presets.get(*index) else {
                return Line::from(Span::styled(format!("{indent}• ???"), style));
            };
            let file_label = p
                .path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let _ = theme;
            Line::from(vec![
                Span::styled(format!("{indent}• "), style),
                Span::styled(p.name.clone(), style),
                Span::styled("    ", style),
                Span::styled(file_label, style.add_modifier(Modifier::DIM)),
            ])
        }
    }
}

fn scroll_for(cursor: usize, total: usize, height: usize) -> usize {
    if total <= height || height == 0 {
        return 0;
    }
    if cursor < height / 2 {
        0
    } else if cursor + height / 2 >= total {
        total - height
    } else {
        cursor - height / 2
    }
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::PathBuf;

    fn preset(name: &str, class_id: &str, cat: &[&str]) -> PresetDescriptor {
        PresetDescriptor {
            path: PathBuf::from(format!("/tmp/{name}.vstpreset")),
            class_id_hex: class_id.to_owned(),
            name: name.to_owned(),
            category_path: cat.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn bus_at_cursor_finds_single_bus() {
        let lines: Vec<String> = vec![
            "bus prophet : vst3 '/x.vst3' plugin 'Prophet-5 V'".into(),
            "voice lead on prophet = \"60\"".into(),
        ]
        .into_iter()
        .collect();
        let got = bus_at_cursor(&lines, 0).unwrap();
        assert_eq!(got, ("prophet".to_owned(), 0));
    }

    #[test]
    fn bus_at_cursor_picks_nearest_preceding() {
        let lines: Vec<String> = vec![
            "bus a : synth".into(),
            "bus b : synth".into(),
            "voice v on b = \"60\"".into(),
        ];
        // Cursor on the voice row: nearest preceding bus is `b` because
        // a `voice ` declaration on line 2 closed `b`'s scope... but
        // `b` is the most recent bus header at or before row 2 with no
        // intervening *bus*-closing declaration *before* row 2.
        // Concretely: row 2 starts with `voice ` which closes `b`'s
        // continuation. There is no preceding row inside `b`'s body
        // before row 2 since b's header is row 1. So at row 2 the
        // cursor sits between b's header and the next declaration:
        // the picker considers row 2 itself the closer, which closes
        // b's scope -> no bus found.
        // We expose this by querying row 1 (cursor on bus b's header):
        let got = bus_at_cursor(&lines, 1).unwrap();
        assert_eq!(got, ("b".to_owned(), 1));
        let got = bus_at_cursor(&lines, 0).unwrap();
        assert_eq!(got, ("a".to_owned(), 0));
    }

    #[test]
    fn bus_at_cursor_handles_continuation_lines() {
        let lines: Vec<String> = vec![
            "bus prophet : vst3 '/x.vst3'".into(),
            "    plugin 'Prophet-5 V'".into(),
            "    @ ch=1".into(),
            "voice lead on prophet = \"60\"".into(),
        ];
        // Cursor on row 1 or 2 sits inside the prophet bus.
        let got = bus_at_cursor(&lines, 1).unwrap();
        assert_eq!(got, ("prophet".to_owned(), 0));
        let got = bus_at_cursor(&lines, 2).unwrap();
        assert_eq!(got, ("prophet".to_owned(), 0));
    }

    #[test]
    fn bus_at_cursor_returns_none_when_no_bus() {
        let lines: Vec<String> = vec!["voice v on x = \"60\"".into()];
        assert!(bus_at_cursor(&lines, 0).is_none());
    }

    #[test]
    fn rewrite_appends_preset_clause_when_absent() {
        let lines: Vec<String> = vec!["bus p : vst3 '/x.vst3' plugin 'Prophet-5 V'".into()];
        let out = rewrite_bus_preset(&lines, 0, "/tmp/Lead.vstpreset");
        assert_eq!(
            out[0],
            "bus p : vst3 '/x.vst3' plugin 'Prophet-5 V' preset '/tmp/Lead.vstpreset'"
        );
    }

    #[test]
    fn rewrite_replaces_existing_preset_clause() {
        let lines: Vec<String> =
            vec!["bus p : vst3 '/x.vst3' plugin 'Prophet-5 V' preset '/tmp/Old.vstpreset'".into()];
        let out = rewrite_bus_preset(&lines, 0, "/tmp/New.vstpreset");
        assert_eq!(
            out[0],
            "bus p : vst3 '/x.vst3' plugin 'Prophet-5 V' preset '/tmp/New.vstpreset'"
        );
    }

    #[test]
    fn rewrite_keeps_other_rows_intact() {
        let lines: Vec<String> = vec![
            "bus p : vst3 '/x.vst3'".into(),
            "voice v on p = \"60\"".into(),
        ];
        let out = rewrite_bus_preset(&lines, 0, "/tmp/X.vstpreset");
        assert_eq!(out[1], "voice v on p = \"60\"");
        assert!(out[0].ends_with("preset '/tmp/X.vstpreset'"));
    }

    #[test]
    fn class_id_filter_only_shows_matching_presets() {
        let presets = vec![
            preset("a", "AAAA0000000000000000000000000000", &["Arturia", "P5"]),
            preset("b", "BBBB0000000000000000000000000000", &["Surge"]),
        ];
        // Build a picker directly with class A presets; the runtime
        // filter happens at the enumerate_presets_for call site, but
        // here we assert the tree only shows what's in the picker.
        let mut only_a = presets.clone();
        only_a.retain(|p| p.class_id_hex.starts_with("AAAA"));
        let picker = PresetPicker::new(
            "x".into(),
            0,
            Some("Plugin A".into()),
            "AAAA0000000000000000000000000000".into(),
            only_a,
        );
        let rows = picker.visible_rows();
        // Expect one folder + one preset.
        assert!(
            rows.iter()
                .any(|r| matches!(r, PickerRow::Category { label, .. } if label == "Arturia"))
        );
        assert!(rows.iter().any(|r| matches!(r, PickerRow::Preset { .. })));
        assert!(
            !rows
                .iter()
                .any(|r| matches!(r, PickerRow::Category { label, .. } if label == "Surge"))
        );
    }

    #[test]
    fn filter_string_narrows_visible_rows() {
        let presets = vec![
            preset(
                "lead-core",
                "AAAA0000000000000000000000000000",
                &["Arturia", "P5"],
            ),
            preset(
                "bass-thump",
                "AAAA0000000000000000000000000000",
                &["Arturia", "P5"],
            ),
        ];
        let mut picker = PresetPicker::new(
            "x".into(),
            0,
            None,
            "AAAA0000000000000000000000000000".into(),
            presets,
        );
        picker.filter = "lead".into();
        let rows = picker.visible_rows();
        // Only the lead-core preset survives.
        let leaves: Vec<&PickerRow> = rows
            .iter()
            .filter(|r| matches!(r, PickerRow::Preset { .. }))
            .collect();
        assert_eq!(leaves.len(), 1);
    }

    #[test]
    fn cursor_clamps_to_visible_rows() {
        let presets = vec![preset("a", "AAAA0000000000000000000000000000", &["Cat"])];
        let mut picker = PresetPicker::new(
            "x".into(),
            0,
            None,
            "AAAA0000000000000000000000000000".into(),
            presets,
        );
        for _ in 0..50 {
            picker.cursor_down();
        }
        let rows = picker.visible_rows();
        assert!(picker.cursor < rows.len());
    }

    #[test]
    fn resolve_vst3_class_id_handles_tuid_selector() {
        let id = "AAAA0000000000000000000000000000";
        let resolved = resolve_vst3_class_id("/x.vst3", Some(id), &[]);
        assert_eq!(resolved.as_deref(), Some(id));
    }

    #[test]
    fn resolve_vst3_class_id_resolves_via_cache() {
        use neume_rt::discovery::{PluginCategory, PluginFormat};
        let desc = PluginDescriptor {
            path: PathBuf::from("/x.vst3"),
            format: PluginFormat::Vst3,
            class_id: "AAAA0000000000000000000000000000".into(),
            name: "Prophet-5 V".into(),
            vendor: "Arturia".into(),
            version: String::new(),
            category: PluginCategory::Instrument,
            subcategories: vec!["Instrument".into()],
        };
        let cache = vec![desc];
        let got = resolve_vst3_class_id("/x.vst3", Some("Prophet-5 V"), &cache).unwrap();
        assert_eq!(got, "AAAA0000000000000000000000000000");
    }

    #[test]
    fn smoke_render_against_test_backend() {
        let presets = vec![preset(
            "lead-core",
            "AAAA0000000000000000000000000000",
            &["Arturia", "Prophet-5 V"],
        )];
        let picker = PresetPicker::new(
            "prophet_soprano".into(),
            0,
            Some("Prophet-5 V".into()),
            "AAAA0000000000000000000000000000".into(),
            presets,
        );
        let theme = Theme::default();
        let backend = TestBackend::new(80, 24);
        let mut term = Terminal::new(backend).unwrap();
        term.draw(|f| draw(f, f.area(), &picker, &theme)).unwrap();
        let buf = term.backend().buffer();
        let mut s = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        assert!(s.contains("Insert Preset"));
        assert!(s.contains("prophet_soprano"));
        assert!(s.contains("Prophet-5 V"));
    }
}
