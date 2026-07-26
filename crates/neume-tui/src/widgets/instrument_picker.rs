//! Ableton-style instrument picker.
//!
//! A modal overlay (toggled with `F4` / `M-i`) that browses every installed
//! VST3 / CLAP plugin classified as an instrument, grouped vendor /
//! subcategory / plugin name. Selecting a leaf inserts a canonical
//!
//! ```text
//! bus <name> : vst3 '<path>' plugin '<class-id>'
//! ```
//!
//! statement at the cursor in the source buffer. The bus name is
//! derived from the plugin name and made unique against any bus already
//! declared in the buffer.
//!
//! Discovery via [`neume_rt::discovery::enumerate_plugins`] runs on a
//! worker thread the first time the picker opens so the UI thread is
//! never blocked for longer than a single channel-poll. While the scan
//! is in flight the body shows a "Scanning plugins..." line.

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

use crossbeam_channel::{Receiver, bounded};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use neume_rt::discovery::{
    PluginCategory, PluginDescriptor, PluginFormat, enumerate_plugins_silenced,
};

use crate::app::App;
use crate::theme::{Role, Theme};

/// Path of indices that identifies a node in the tree (vendor /
/// subcategory / plugin / class). Empty path is the (virtual) root.
pub type NodePath = Vec<usize>;

/// Global opt-out switch consulted by [`InstrumentPickerState::open`]
/// before kicking a real-plugin scan. Tests flip this through
/// [`skip_plugin_scan_for_tests`] so they don't load arbitrary system
/// plugin DLLs.
static SKIP_PLUGIN_SCAN: AtomicBool = AtomicBool::new(false);

/// Permanently skip the background plugin scan in this process. Used
/// by integration tests; production code never calls this.
pub fn skip_plugin_scan_for_tests() {
    SKIP_PLUGIN_SCAN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Read-side of [`skip_plugin_scan_for_tests`]; consulted by
/// `App::ensure_plugin_cache` so the App-level scan honours the same
/// opt-out as the picker's own scan.
#[must_use]
pub fn plugin_scan_skipped() -> bool {
    SKIP_PLUGIN_SCAN.load(std::sync::atomic::Ordering::Relaxed)
}

/// State for the instrument picker overlay.
#[derive(Default)]
pub struct InstrumentPickerState {
    /// `true` while the modal is shown.
    pub open: bool,
    /// Filter text typed into the `/`-mode buffer.
    pub filter: String,
    /// `true` when the `/` filter input owns key events.
    pub filter_focused: bool,
    /// Cursor position in the visible flattened tree.
    pub cursor: NodePath,
    /// Expanded nodes (one entry per expanded vendor / subcategory).
    pub expanded: HashSet<NodePath>,
    /// Cached plugin list once discovery has completed.
    pub cache: Option<Vec<PluginDescriptor>>,
    /// Receiver for an in-flight background discovery scan.
    pub scan_rx: Option<Receiver<Vec<PluginDescriptor>>>,
    /// `true` while a scan is running (so the body shows a spinner line).
    pub scanning: bool,
}

impl InstrumentPickerState {
    /// Open the picker. Triggers a background scan the first time
    /// (subsequent opens reuse the cached descriptor list).
    ///
    /// The real-plugin scan is skipped when
    /// [`skip_plugin_scan_for_tests`] has been called: integration
    /// tests opt in so they don't load arbitrary system plugin DLLs
    /// on a background thread. Some installed plugins call `abort()`
    /// during non-host-driven inspection; that brings down the whole
    /// test process well after `alt_i_opens_instrument_picker` has
    /// reported `ok`, surfacing as a SIGABRT in a later test.
    pub fn open(&mut self) {
        self.open = true;
        self.filter_focused = false;
        if self.cache.is_none() && self.scan_rx.is_none() {
            if SKIP_PLUGIN_SCAN.load(std::sync::atomic::Ordering::Relaxed) {
                self.cache = Some(Vec::new());
            } else {
                self.start_scan(enumerate_plugins_silenced);
            }
        }
    }

    /// Close the picker, retaining the cache + cursor for next time.
    pub fn close(&mut self) {
        self.open = false;
        self.filter_focused = false;
    }

    /// Kick off a discovery scan on a worker thread; the result is
    /// posted through a crossbeam channel and drained by `pump`.
    pub fn start_scan(&mut self, scanner: fn() -> Vec<PluginDescriptor>) {
        let (tx, rx) = bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send(scanner());
        });
        self.scan_rx = Some(rx);
        self.scanning = true;
    }

    /// Drain a completed scan into the cache. Safe to call every UI
    /// tick: no-op when no scan is in flight or the worker is still
    /// running.
    pub fn pump(&mut self) {
        if let Some(rx) = &self.scan_rx {
            if let Ok(plugins) = rx.try_recv() {
                self.cache = Some(plugins);
                self.scan_rx = None;
                self.scanning = false;
            }
        }
    }

    /// Inject a descriptor list directly (used by tests to avoid the
    /// background scan).
    pub fn set_cache(&mut self, descriptors: Vec<PluginDescriptor>) {
        self.cache = Some(descriptors);
        self.scan_rx = None;
        self.scanning = false;
    }
}

// ---------------------------------------------------------------------
// Tree model
// ---------------------------------------------------------------------

/// One node in the picker tree. Leaves carry a reference to their
/// backing descriptor; branches own a `name` and child list.
#[derive(Clone, Debug)]
pub enum Node<'a> {
    /// A grouping node (vendor or subcategory).
    Group {
        /// Display label shown in the body.
        label: String,
        /// Children of this group (groups or leaves, depending on depth).
        children: Vec<Node<'a>>,
    },
    /// A leaf bound to a single plugin descriptor.
    Leaf(&'a PluginDescriptor),
}

impl<'a> Node<'a> {
    /// Display label.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Group { label, .. } => label,
            Self::Leaf(d) => &d.name,
        }
    }

    /// Group children (empty for leaves).
    #[must_use]
    pub fn children(&self) -> &[Node<'a>] {
        match self {
            Self::Group { children, .. } => children,
            Self::Leaf(_) => &[],
        }
    }

    /// `true` if this node is a leaf.
    #[must_use]
    pub fn is_leaf(&self) -> bool {
        matches!(self, Self::Leaf(_))
    }
}

/// Build the picker tree from a descriptor slice. Only descriptors
/// classified as `Instrument` or `Both` appear. Grouping:
/// vendor -> first subcategory (or "Other") -> plugin name -> class id
/// (when more than one class for the same plugin name).
#[must_use]
pub fn build_tree(descriptors: &[PluginDescriptor]) -> Vec<Node<'_>> {
    // Bucket by vendor then by subcategory then by plugin name.
    let mut vendor_order: Vec<String> = Vec::new();
    let mut by_vendor: std::collections::BTreeMap<String, Vec<&PluginDescriptor>> =
        std::collections::BTreeMap::new();
    for d in descriptors {
        if !is_instrument(d) {
            continue;
        }
        if !by_vendor.contains_key(&d.vendor) {
            vendor_order.push(d.vendor.clone());
        }
        by_vendor.entry(d.vendor.clone()).or_default().push(d);
    }
    let mut vendors: Vec<Node<'_>> = Vec::with_capacity(by_vendor.len());
    for vendor in &vendor_order {
        let Some(items) = by_vendor.get(vendor) else {
            continue;
        };
        let mut by_sub: std::collections::BTreeMap<String, Vec<&PluginDescriptor>> =
            std::collections::BTreeMap::new();
        for d in items {
            let sub = first_subcategory(d);
            by_sub.entry(sub).or_default().push(d);
        }
        let mut sub_children: Vec<Node<'_>> = Vec::with_capacity(by_sub.len());
        for (sub_label, plugins) in by_sub {
            let mut by_name: std::collections::BTreeMap<String, Vec<&PluginDescriptor>> =
                std::collections::BTreeMap::new();
            for d in plugins {
                by_name.entry(d.name.clone()).or_default().push(d);
            }
            let mut name_children: Vec<Node<'_>> = Vec::with_capacity(by_name.len());
            for (name, group) in by_name {
                if group.len() == 1 {
                    name_children.push(Node::Leaf(group[0]));
                } else {
                    // Multiple classes ship under the same display name;
                    // expose each as a sibling leaf labelled by class id.
                    let leaves: Vec<Node<'_>> = group.into_iter().map(Node::Leaf).collect();
                    name_children.push(Node::Group {
                        label: name,
                        children: leaves,
                    });
                }
            }
            sub_children.push(Node::Group {
                label: sub_label,
                children: name_children,
            });
        }
        vendors.push(Node::Group {
            label: vendor.clone(),
            children: sub_children,
        });
    }
    vendors
}

fn is_instrument(d: &PluginDescriptor) -> bool {
    matches!(
        d.category,
        PluginCategory::Instrument | PluginCategory::Both
    )
}

fn first_subcategory(d: &PluginDescriptor) -> String {
    for s in &d.subcategories {
        let lower = s.to_ascii_lowercase();
        // Skip the bare "Instrument" tag - it's the parent classifier.
        if lower == "instrument" || lower == "fx" || lower == "audio-effect" {
            continue;
        }
        return s.clone();
    }
    "Other".to_owned()
}

/// Substring case-insensitive match against the leaf name + its
/// vendor. Mirrors what the user expects from an Ableton-style filter.
#[must_use]
pub fn descriptor_matches(d: &PluginDescriptor, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let n = needle.to_ascii_lowercase();
    d.name.to_ascii_lowercase().contains(&n) || d.vendor.to_ascii_lowercase().contains(&n)
}

/// Walk the tree, recursively retaining any branch that has at least
/// one descendant leaf matching `needle`. Empty needle keeps everything.
#[must_use]
pub fn filter_tree<'a>(roots: &[Node<'a>], needle: &str) -> Vec<Node<'a>> {
    if needle.is_empty() {
        return roots.to_vec();
    }
    let mut out = Vec::new();
    for n in roots {
        if let Some(kept) = filter_node(n, needle) {
            out.push(kept);
        }
    }
    out
}

fn filter_node<'a>(node: &Node<'a>, needle: &str) -> Option<Node<'a>> {
    match node {
        Node::Leaf(d) => {
            if descriptor_matches(d, needle) {
                Some(Node::Leaf(d))
            } else {
                None
            }
        }
        Node::Group { label, children } => {
            let kept: Vec<Node<'a>> = children
                .iter()
                .filter_map(|c| filter_node(c, needle))
                .collect();
            if kept.is_empty() {
                None
            } else {
                Some(Node::Group {
                    label: label.clone(),
                    children: kept,
                })
            }
        }
    }
}

// ---------------------------------------------------------------------
// Flattening / cursor navigation
// ---------------------------------------------------------------------

/// One visible row in the rendered tree.
#[derive(Clone, Debug)]
pub struct VisibleRow<'a> {
    /// Path into the (filtered) tree.
    pub path: NodePath,
    /// Nesting depth (0 for vendor nodes).
    pub depth: usize,
    /// Backing tree node.
    pub node: Node<'a>,
}

/// Flatten the tree into the row sequence the user sees, honouring
/// `expanded`. When a filter is active, every surviving branch is
/// shown expanded regardless of `expanded`.
#[must_use]
pub fn flatten<'a, S: std::hash::BuildHasher>(
    roots: &[Node<'a>],
    expanded: &HashSet<NodePath, S>,
    auto_expand: bool,
) -> Vec<VisibleRow<'a>> {
    let mut out = Vec::new();
    for (i, node) in roots.iter().enumerate() {
        flatten_into(node, &vec![i], 0, expanded, auto_expand, &mut out);
    }
    out
}

fn flatten_into<'a, S: std::hash::BuildHasher>(
    node: &Node<'a>,
    path: &NodePath,
    depth: usize,
    expanded: &HashSet<NodePath, S>,
    auto_expand: bool,
    out: &mut Vec<VisibleRow<'a>>,
) {
    out.push(VisibleRow {
        path: path.clone(),
        depth,
        node: node.clone(),
    });
    if node.is_leaf() {
        return;
    }
    let show_children = auto_expand || expanded.contains(path);
    if !show_children {
        return;
    }
    for (i, child) in node.children().iter().enumerate() {
        let mut child_path = path.clone();
        child_path.push(i);
        flatten_into(child, &child_path, depth + 1, expanded, auto_expand, out);
    }
}

// ---------------------------------------------------------------------
// DSL emission
// ---------------------------------------------------------------------

/// Format a canonical `bus` declaration for `descriptor`, naming it
/// `name`. Matches [`neume_dsl::unparse()`]'s output exactly: single
/// quotes around the path and the plugin / class id.
#[must_use]
pub fn format_bus_statement(name: &str, descriptor: &PluginDescriptor) -> String {
    let tag = match descriptor.format {
        PluginFormat::Vst3 => "vst3",
        PluginFormat::Clap => "clap",
    };
    let path = descriptor.path.to_string_lossy();
    format!(
        "bus {name} : {tag} '{path}' plugin '{class}'",
        class = descriptor.class_id,
    )
}

/// Derive a snake_case bus name from `plugin_name`, then suffix `_2`,
/// `_3`, ... until it doesn't collide with `existing`. Falls back to
/// `bus` when the plugin name has no alphanumeric characters.
#[must_use]
pub fn derive_unique_bus_name<S: std::hash::BuildHasher>(
    plugin_name: &str,
    existing: &HashSet<String, S>,
) -> String {
    let mut base: String = plugin_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    // Collapse runs of `_` and trim leading / trailing underscores.
    let mut collapsed = String::with_capacity(base.len());
    let mut last_underscore = false;
    for c in base.drain(..) {
        if c == '_' {
            if !last_underscore {
                collapsed.push('_');
            }
            last_underscore = true;
        } else {
            collapsed.push(c);
            last_underscore = false;
        }
    }
    let trimmed = collapsed.trim_matches('_').to_owned();
    let base = if trimmed.is_empty() {
        "bus".to_owned()
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("b_{trimmed}")
    } else {
        trimmed
    };
    if !existing.contains(&base) {
        return base;
    }
    let mut i: usize = 2;
    loop {
        let candidate = format!("{base}_{i}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        i += 1;
    }
}

/// Lift the set of bus names declared in `source` by scanning for the
/// canonical `bus <ident>` prefix the unparser emits. A plain text
/// scan is sufficient: the picker only needs uniqueness within the
/// editor buffer, and the unparser always writes one bus per line.
#[must_use]
pub fn existing_bus_names(source: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for raw in source.lines() {
        let line = raw.trim_start();
        let Some(rest) = line.strip_prefix("bus") else {
            continue;
        };
        let rest = match rest.chars().next() {
            Some(c) if c.is_whitespace() => rest.trim_start(),
            _ => continue,
        };
        let ident: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !ident.is_empty() {
            out.insert(ident);
        }
    }
    out
}

// ---------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------

/// Draw the picker over `area` when [`InstrumentPickerState::open`].
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let state = &app.instrument_picker;
    if !state.open {
        return;
    }
    let theme = &app.theme;
    let outer = centre(area, 78, 22);
    frame.render_widget(Clear, outer);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(format!(
            " Insert Instrument ({}) ",
            crate::keymap::INSTRUMENT_PICKER.label
        ))
        .title_style(theme.style(Role::Section).add_modifier(Modifier::BOLD));
    let inner = block.inner(outer);
    frame.render_widget(block, outer);

    let lines = body_lines(state, theme, inner.height as usize);
    frame.render_widget(Paragraph::new(lines), inner);
}

fn body_lines(state: &InstrumentPickerState, theme: &Theme, max_rows: usize) -> Vec<Line<'static>> {
    let dim = theme.style(Role::ForegroundDim);
    let fg = theme.style(Role::Foreground);
    let highlight = fg.add_modifier(Modifier::REVERSED);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let filter_prefix = if state.filter_focused {
        "Filter> "
    } else {
        "Filter: "
    };
    lines.push(Line::from(Span::styled(
        format!("{filter_prefix}{}", state.filter),
        fg,
    )));
    lines.push(Line::from(Span::styled(String::new(), fg)));

    let Some(cache) = state.cache.as_ref() else {
        lines.push(Line::from(Span::styled(
            if state.scanning {
                "Scanning plugins..."
            } else {
                "(no plugin discovery cache; open again to retry)"
            }
            .to_owned(),
            dim,
        )));
        return lines;
    };
    let tree = build_tree(cache);
    let filtered = filter_tree(&tree, &state.filter);
    let auto_expand = !state.filter.is_empty();
    let rows = flatten(&filtered, &state.expanded, auto_expand);
    if rows.is_empty() {
        lines.push(Line::from(Span::styled(
            "(no instruments matched)".to_owned(),
            dim,
        )));
        return lines;
    }

    let cursor_index = rows
        .iter()
        .position(|r| r.path == state.cursor)
        .unwrap_or(0);
    let body_room = max_rows.saturating_sub(3);
    let (start, end) = window(cursor_index, rows.len(), body_room);
    for (i, row) in rows.iter().enumerate().take(end).skip(start) {
        let style = if i == cursor_index { highlight } else { fg };
        lines.push(format_row(row, style));
    }
    lines.push(Line::from(Span::styled(
        "  Enter: insert  -  Tab: expand  -  /: filter  -  Esc: cancel".to_owned(),
        dim,
    )));
    lines
}

fn window(cursor: usize, total: usize, room: usize) -> (usize, usize) {
    if total <= room || room == 0 {
        return (0, total);
    }
    let half = room / 2;
    let start = cursor.saturating_sub(half);
    let end = (start + room).min(total);
    let start = end.saturating_sub(room);
    (start, end)
}

fn format_row(row: &VisibleRow<'_>, style: Style) -> Line<'static> {
    let indent: String = "  ".repeat(row.depth);
    let glyph = match &row.node {
        Node::Group { .. } => "v ",
        Node::Leaf(_) => "- ",
    };
    let tail = match &row.node {
        Node::Group { .. } => String::new(),
        Node::Leaf(d) => {
            let tag = match d.format {
                PluginFormat::Vst3 => "VST3",
                PluginFormat::Clap => "CLAP",
            };
            let id = truncate(&d.class_id, 24);
            format!("   {tag}  {id}")
        }
    };
    let label = row.node.label();
    let body = format!("{indent}{glyph}{label}{tail}");
    Line::from(Span::styled(body, style))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('.');
        out
    }
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
}

// ---------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn desc(
        name: &str,
        vendor: &str,
        format: PluginFormat,
        category: PluginCategory,
        subs: &[&str],
    ) -> PluginDescriptor {
        PluginDescriptor {
            path: PathBuf::from(format!("/plugins/{name}")),
            format,
            class_id: format!("CID-{name}"),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: "1.0".to_owned(),
            category,
            subcategories: subs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn fixture() -> Vec<PluginDescriptor> {
        vec![
            desc(
                "Prophet-5 V",
                "Arturia",
                PluginFormat::Vst3,
                PluginCategory::Instrument,
                &["Instrument", "Synth"],
            ),
            desc(
                "Jun-1 V",
                "Arturia",
                PluginFormat::Vst3,
                PluginCategory::Instrument,
                &["Instrument", "Synth"],
            ),
            desc(
                "Drum Brute",
                "Arturia",
                PluginFormat::Vst3,
                PluginCategory::Instrument,
                &["Instrument", "Drum"],
            ),
            desc(
                "Surge XT",
                "Surge Synth Team",
                PluginFormat::Clap,
                PluginCategory::Instrument,
                &["instrument", "synthesizer"],
            ),
            desc(
                "Pro-Q 3",
                "FabFilter",
                PluginFormat::Vst3,
                PluginCategory::Effect,
                &["Fx", "EQ"],
            ),
        ]
    }

    #[test]
    fn build_tree_only_keeps_instruments() {
        let fx = fixture();
        let tree = build_tree(&fx);
        let vendor_labels: Vec<&str> = tree.iter().map(Node::label).collect();
        assert!(vendor_labels.contains(&"Arturia"));
        assert!(vendor_labels.contains(&"Surge Synth Team"));
        assert!(
            !vendor_labels.contains(&"FabFilter"),
            "effect-only vendors must not appear in the instrument picker"
        );
    }

    #[test]
    fn build_tree_groups_by_subcategory() {
        let fx = fixture();
        let tree = build_tree(&fx);
        let arturia = tree
            .iter()
            .find(|n| n.label() == "Arturia")
            .expect("Arturia vendor node");
        let subs: Vec<&str> = arturia.children().iter().map(Node::label).collect();
        assert!(subs.contains(&"Synth"));
        assert!(subs.contains(&"Drum"));
    }

    #[test]
    fn filter_tree_narrows_to_match() {
        let fx = fixture();
        let tree = build_tree(&fx);
        let filtered = filter_tree(&tree, "prophet");
        let rows = flatten(&filtered, &HashSet::new(), true);
        let leaf_names: Vec<&str> = rows
            .iter()
            .filter(|r| r.node.is_leaf())
            .map(|r| r.node.label())
            .collect();
        assert_eq!(leaf_names, vec!["Prophet-5 V"]);
    }

    #[test]
    fn filter_tree_matches_vendor() {
        let fx = fixture();
        let tree = build_tree(&fx);
        let filtered = filter_tree(&tree, "Surge");
        let rows = flatten(&filtered, &HashSet::new(), true);
        let leaf_names: Vec<&str> = rows
            .iter()
            .filter(|r| r.node.is_leaf())
            .map(|r| r.node.label())
            .collect();
        assert_eq!(leaf_names, vec!["Surge XT"]);
    }

    #[test]
    fn flatten_respects_expanded_set() {
        let fx = fixture();
        let tree = build_tree(&fx);
        let rows = flatten(&tree, &HashSet::new(), false);
        // Only vendor rows appear when nothing is expanded.
        assert!(rows.iter().all(|r| r.depth == 0));
        let mut expanded = HashSet::new();
        expanded.insert(vec![0]); // expand vendor 0
        let rows2 = flatten(&tree, &expanded, false);
        assert!(rows2.iter().any(|r| r.depth == 1));
    }

    #[test]
    fn format_bus_statement_matches_unparse_form() {
        let d = desc(
            "Prophet-5 V",
            "Arturia",
            PluginFormat::Vst3,
            PluginCategory::Instrument,
            &["Instrument", "Synth"],
        );
        let stmt = format_bus_statement("prophet_5_v", &d);
        assert_eq!(
            stmt,
            "bus prophet_5_v : vst3 '/plugins/Prophet-5 V' plugin 'CID-Prophet-5 V'"
        );
    }

    #[test]
    fn format_bus_statement_uses_clap_tag_for_clap() {
        let d = desc(
            "Surge XT",
            "Surge Synth Team",
            PluginFormat::Clap,
            PluginCategory::Instrument,
            &["synthesizer"],
        );
        let stmt = format_bus_statement("surge_xt", &d);
        assert!(stmt.starts_with("bus surge_xt : clap '/plugins/Surge XT' plugin '"));
    }

    #[test]
    fn derive_unique_bus_name_snake_cases_and_uniquifies() {
        let mut existing = HashSet::new();
        let a = derive_unique_bus_name("Prophet-5 V", &existing);
        assert_eq!(a, "prophet_5_v");
        existing.insert(a);
        let b = derive_unique_bus_name("Prophet-5 V", &existing);
        assert_eq!(b, "prophet_5_v_2");
        existing.insert(b);
        let c = derive_unique_bus_name("Prophet-5 V", &existing);
        assert_eq!(c, "prophet_5_v_3");
    }

    #[test]
    fn derive_unique_bus_name_handles_digit_prefix() {
        let existing = HashSet::new();
        let n = derive_unique_bus_name("808 Drums", &existing);
        assert_eq!(n, "b_808_drums");
    }

    #[test]
    fn derive_unique_bus_name_falls_back_when_empty() {
        let existing = HashSet::new();
        assert_eq!(derive_unique_bus_name("---", &existing), "bus");
    }

    #[test]
    fn existing_bus_names_scans_buffer() {
        let src = "bus drums : device 'kit'\nbus prophet : vst3 '/x' plugin 'Y'\nvoice v on drums = \"60\"\n";
        let names = existing_bus_names(src);
        assert!(names.contains("drums"));
        assert!(names.contains("prophet"));
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn existing_bus_names_ignores_bus_inside_words() {
        let src = "busload of stuff\n# bus commented\n";
        let names = existing_bus_names(src);
        assert!(
            names.is_empty(),
            "should not match `busload` or comment line"
        );
    }

    #[test]
    fn render_smoke_test_does_not_panic() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut app = App::new();
        app.instrument_picker.set_cache(fixture());
        app.instrument_picker.open = true;
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                text.push_str(buf[(x, y)].symbol());
            }
            text.push('\n');
        }
        assert!(text.contains("Insert Instrument"), "title missing:\n{text}");
        assert!(text.contains("Arturia"), "expected vendor:\n{text}");
    }

    #[test]
    fn render_shows_scanning_when_no_cache_yet() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut app = App::new();
        app.instrument_picker.open = true;
        app.instrument_picker.scanning = true;
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, f.area(), &app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                text.push_str(buf[(x, y)].symbol());
            }
            text.push('\n');
        }
        assert!(text.contains("Scanning"), "expected scanning hint:\n{text}");
    }
}
