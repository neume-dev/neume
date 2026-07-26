//! Waveform scope: oscilloscope-style view of the master output (or
//! a per-track tap) using Unicode block characters.
//!
//! The audio thread writes interleaved-stereo samples into a
//! [`neume_live::MonitorTaps`] producer; this widget pulls a fresh
//! batch from the matching [`ringbuf::HeapCons`] each render and keeps
//! a bounded rolling window so the display stays continuous even when
//! the audio thread renders larger blocks than the UI consumes per
//! tick.
//!
//! Visual semantics:
//!
//! - Two stacked plots (left over right); each column is one
//!   horizontal sample bin reduced to a peak amplitude over the
//!   sub-window the column covers.
//! - The vertical axis is mapped through [`AmplitudeScale`]; auto-gain
//!   tracks the rolling window's peak, while fixed-dBFS clamps to a
//!   user-chosen ceiling.
//! - When [`TriggerConfig`] is engaged, the leftmost column aligns to
//!   the first zero crossing of the configured edge inside the
//!   window; this turns a periodic signal into a stable picture
//!   instead of a sliding waterfall.

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ringbuf::HeapCons;
use ringbuf::traits::Consumer;

use crate::theme::{Role, Theme};

/// Block-character ramp (8 vertical bins).
const VERTICAL_RAMP: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];

/// Time window the scope renders.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TimeWindow {
    /// One millisecond per screen.
    Ms1,
    /// Ten milliseconds per screen.
    Ms10,
    /// One hundred milliseconds per screen.
    Ms100,
    /// One second per screen.
    Sec1,
}

impl TimeWindow {
    /// Window length in seconds.
    #[must_use]
    pub fn seconds(self) -> f32 {
        match self {
            TimeWindow::Ms1 => 0.001,
            TimeWindow::Ms10 => 0.010,
            TimeWindow::Ms100 => 0.100,
            TimeWindow::Sec1 => 1.000,
        }
    }

    /// Cycle to the next coarser window.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            TimeWindow::Ms1 => TimeWindow::Ms10,
            TimeWindow::Ms10 => TimeWindow::Ms100,
            TimeWindow::Ms100 => TimeWindow::Sec1,
            TimeWindow::Sec1 => TimeWindow::Ms1,
        }
    }

    /// Compact label for the title bar.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            TimeWindow::Ms1 => "1ms",
            TimeWindow::Ms10 => "10ms",
            TimeWindow::Ms100 => "100ms",
            TimeWindow::Sec1 => "1s",
        }
    }
}

/// Vertical-scale strategy.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum AmplitudeScale {
    /// Auto-gain to the rolling window's instantaneous peak.
    Auto,
    /// Fixed range expressed in dBFS (`-6.0` etc). `0.0` is unity.
    FixedDbfs(f32),
}

impl AmplitudeScale {
    /// Compact label for the title bar.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            AmplitudeScale::Auto => "auto".to_owned(),
            AmplitudeScale::FixedDbfs(db) => format!("{db:+.0}dB"),
        }
    }
}

/// Trigger-edge polarity.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TriggerEdge {
    /// Trigger on negative-to-positive crossings.
    Rising,
    /// Trigger on positive-to-negative crossings.
    Falling,
}

/// Triggered-display configuration.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TriggerConfig {
    /// `true` to align the leftmost column to a zero crossing.
    pub enabled: bool,
    /// Which edge satisfies the trigger.
    pub edge: TriggerEdge,
    /// Threshold the signal must cross (in raw sample magnitude).
    /// `0.0` is the canonical zero crossing.
    pub threshold: f32,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            edge: TriggerEdge::Rising,
            threshold: 0.0,
        }
    }
}

/// Source of the scope plot.
#[derive(Clone, Debug, PartialEq)]
pub enum ScopeSource {
    /// The master stereo output.
    Master,
    /// A per-track tap, identified by track index + display name.
    Track {
        /// Absolute track index in `Session.tracks`.
        index: usize,
        /// Display name copied from the track.
        name: String,
    },
}

impl ScopeSource {
    /// Compact label for the title bar.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            ScopeSource::Master => "master".to_owned(),
            ScopeSource::Track { name, index } => format!("{name}#{index}"),
        }
    }
}

/// UI-thread state for the waveform scope.
pub struct Scope {
    /// Master tap (always installed when the runtime is monitored).
    master_consumer: Option<HeapCons<f32>>,
    /// Per-track tap (installed via `:scope <track>`).
    track_consumer: Option<HeapCons<f32>>,
    /// Source the scope is currently displaying.
    pub source: ScopeSource,
    /// Configured time window.
    pub time_window: TimeWindow,
    /// Configured vertical scale.
    pub amp_scale: AmplitudeScale,
    /// Trigger configuration.
    pub trigger: TriggerConfig,
    /// Rolling window of left-channel samples.
    ring_l: VecDeque<f32>,
    /// Rolling window of right-channel samples.
    ring_r: VecDeque<f32>,
    /// Sample rate reported by the runtime; used to size the window.
    pub sample_rate: u32,
    /// Maximum number of samples kept in the rolling window. Sized so
    /// the deepest configured time window plus a fudge factor fits.
    capacity: usize,
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

impl Scope {
    /// Construct an empty scope viewing the master output at the
    /// default sample rate.
    #[must_use]
    pub fn new() -> Self {
        Self {
            master_consumer: None,
            track_consumer: None,
            source: ScopeSource::Master,
            time_window: TimeWindow::Ms100,
            amp_scale: AmplitudeScale::Auto,
            trigger: TriggerConfig::default(),
            ring_l: VecDeque::new(),
            ring_r: VecDeque::new(),
            sample_rate: 48_000,
            capacity: 48_000 * 2,
        }
    }

    /// Install the master-tap consumer (interleaved-stereo samples).
    pub fn set_master_consumer(&mut self, cons: HeapCons<f32>) {
        self.master_consumer = Some(cons);
    }

    /// Install a per-track tap consumer.
    pub fn set_track_consumer(&mut self, cons: HeapCons<f32>) {
        self.track_consumer = Some(cons);
    }

    /// Forget any per-track tap.
    pub fn clear_track_consumer(&mut self) {
        self.track_consumer = None;
        if let ScopeSource::Track { .. } = self.source {
            self.source = ScopeSource::Master;
        }
    }

    /// Update the sample-rate hint; the rolling-window capacity is
    /// resized so the deepest configured window still fits.
    pub fn set_sample_rate(&mut self, sr: u32) {
        if sr == 0 || sr == self.sample_rate {
            return;
        }
        self.sample_rate = sr;
        self.capacity = (sr as usize).saturating_mul(2);
        // Trim back to the new capacity if it shrank.
        while self.ring_l.len() > self.capacity {
            self.ring_l.pop_front();
        }
        while self.ring_r.len() > self.capacity {
            self.ring_r.pop_front();
        }
    }

    /// Pull all pending interleaved-stereo samples from whichever tap
    /// matches the active source and append them to the rolling
    /// window. Called once per UI tick.
    pub fn drain(&mut self) {
        let cons: Option<&mut HeapCons<f32>> = match self.source {
            ScopeSource::Master => self.master_consumer.as_mut(),
            ScopeSource::Track { .. } => self.track_consumer.as_mut(),
        };
        let Some(cons) = cons else {
            // Without an active tap we keep showing the most recent
            // window; intentionally do not clear so freezing the
            // runtime mid-bar still renders the latest frame.
            return;
        };
        // Drain all the cons by polling try_pop. Even-indexed samples
        // are left, odd are right.
        let mut interleaved_parity = self.ring_l.len() + self.ring_r.len();
        while let Some(s) = cons.try_pop() {
            if interleaved_parity.is_multiple_of(2) {
                if self.ring_l.len() == self.capacity {
                    self.ring_l.pop_front();
                }
                self.ring_l.push_back(s);
            } else {
                if self.ring_r.len() == self.capacity {
                    self.ring_r.pop_front();
                }
                self.ring_r.push_back(s);
            }
            interleaved_parity = interleaved_parity.wrapping_add(1);
        }
    }

    /// Drop the rolling window. Used by `:scope <track>` when the
    /// source switches so the new picture starts fresh.
    pub fn clear_window(&mut self) {
        self.ring_l.clear();
        self.ring_r.clear();
    }

    /// Active source.
    #[must_use]
    pub fn source(&self) -> &ScopeSource {
        &self.source
    }

    /// Switch source. Clears the rolling window so the new signal
    /// renders without leftover samples from the old source.
    pub fn switch_source(&mut self, source: ScopeSource) {
        self.source = source;
        self.clear_window();
    }

    /// Cycle the time-window setting.
    pub fn cycle_window(&mut self) {
        self.time_window = self.time_window.next();
    }

    /// Toggle between auto-gain and fixed -6 dBFS.
    pub fn toggle_amp_scale(&mut self) {
        self.amp_scale = match self.amp_scale {
            AmplitudeScale::Auto => AmplitudeScale::FixedDbfs(-6.0),
            AmplitudeScale::FixedDbfs(_) => AmplitudeScale::Auto,
        };
    }

    /// Toggle triggered display.
    pub fn toggle_trigger(&mut self) {
        self.trigger.enabled = !self.trigger.enabled;
    }

    /// Number of samples currently in the left ring.
    #[must_use]
    pub fn ring_len_l(&self) -> usize {
        self.ring_l.len()
    }

    /// Number of samples currently in the right ring.
    #[must_use]
    pub fn ring_len_r(&self) -> usize {
        self.ring_r.len()
    }

    /// Render the rolling window into two equal-height plots. The
    /// caller owns whether to draw a border + title; this method only
    /// produces the plot body so it can be embedded inside any frame.
    #[must_use]
    pub fn build_plots(&self, plot_height: u16, plot_width: u16) -> (Vec<String>, Vec<String>) {
        let window_samples = self.window_samples().max(plot_width as usize);
        let l = window_at_end(&self.ring_l, window_samples);
        let r = window_at_end(&self.ring_r, window_samples);
        let (l, r) = if self.trigger.enabled {
            apply_trigger(l, r, plot_width as usize, self.trigger)
        } else {
            (l, r)
        };
        let scale = match self.amp_scale {
            AmplitudeScale::Auto => {
                let peak = peak_abs(&l).max(peak_abs(&r));
                if peak < 1e-4 { 1.0 } else { peak }
            }
            AmplitudeScale::FixedDbfs(db) => db_to_linear(db).max(1e-6),
        };
        let left_plot = render_plot(&l, plot_width as usize, plot_height as usize, scale);
        let right_plot = render_plot(&r, plot_width as usize, plot_height as usize, scale);
        (left_plot, right_plot)
    }

    /// Number of samples covered by the configured time window at the
    /// current sample rate.
    #[must_use]
    pub fn window_samples(&self) -> usize {
        ((self.sample_rate as f32) * self.time_window.seconds()) as usize
    }
}

/// Slice the most-recent `n` samples out of `ring` into an owned
/// `Vec` for downstream rendering. `Vec` makes the trigger / scale
/// code simpler without measurable cost at the UI's 30 Hz rate.
fn window_at_end(ring: &VecDeque<f32>, n: usize) -> Vec<f32> {
    if ring.len() <= n {
        return ring.iter().copied().collect();
    }
    let start = ring.len() - n;
    ring.iter().skip(start).copied().collect()
}

/// Align `samples` so a zero-crossing of the configured edge sits in
/// the leftmost column of the display. Falls back to no shift when no
/// crossing is found inside the visible window.
fn apply_trigger(
    left: Vec<f32>,
    right: Vec<f32>,
    plot_width: usize,
    trig: TriggerConfig,
) -> (Vec<f32>, Vec<f32>) {
    if left.is_empty() || plot_width == 0 {
        return (left, right);
    }
    // Search the visible window's left half so the trigger has room to
    // render a stable picture to the right.
    let search_end = plot_width.min(left.len());
    let crossing = (1..search_end).find(|&i| {
        let prev = left[i - 1];
        let cur = left[i];
        match trig.edge {
            TriggerEdge::Rising => prev <= trig.threshold && cur > trig.threshold,
            TriggerEdge::Falling => prev >= trig.threshold && cur < trig.threshold,
        }
    });
    match crossing {
        Some(idx) if idx < left.len() => {
            let l = left[idx..].to_vec();
            let r = if right.len() > idx {
                right[idx..].to_vec()
            } else {
                right
            };
            (l, r)
        }
        _ => (left, right),
    }
}

/// Reduce `samples` into `cols` horizontal columns at `rows` vertical
/// resolution. `scale` is the linear value that maps to the top of the
/// plot; the bin tile is drawn from the absolute peak per column so
/// fast transients survive the down-sampling.
fn render_plot(samples: &[f32], cols: usize, rows: usize, scale: f32) -> Vec<String> {
    let mut grid = vec![vec![' '; cols]; rows.max(1)];
    if samples.is_empty() || cols == 0 || rows == 0 {
        return grid_to_strings(&grid);
    }
    let total = samples.len();
    let mid = rows / 2;
    // Each side of the midline gets `half_rows` cells.
    let half_rows = mid.max(rows - mid);
    let full = VERTICAL_RAMP[VERTICAL_RAMP.len() - 1];
    // Pre-compute per-column peaks first so the write phase iterates
    // over `(col, peak)` pairs rather than naked indices.
    let peaks: Vec<f32> = (0..cols)
        .map(|c| {
            let start = (c * total) / cols;
            let end = ((c + 1) * total / cols).max(start + 1).min(total);
            samples[start..end]
                .iter()
                .copied()
                .fold(0.0_f32, |acc, s| acc.max((s / scale).abs()))
                .min(1.0)
        })
        .collect();
    for (c, &peak) in peaks.iter().enumerate() {
        // Total rows of fill on each side (split symmetrically from
        // the centre). For peak=1.0 we fill all `half_rows`; for
        // partial peaks we render a fractional tile on the outermost
        // row.
        let span = (peak * half_rows as f32 * VERTICAL_RAMP.len() as f32) as usize;
        if span == 0 {
            continue;
        }
        let full_cells = span / VERTICAL_RAMP.len();
        let frac_idx = span % VERTICAL_RAMP.len();
        for k in 0..full_cells {
            if mid > k {
                grid[mid - 1 - k][c] = full;
            }
        }
        if frac_idx > 0 && mid > full_cells {
            grid[mid - 1 - full_cells][c] = VERTICAL_RAMP[frac_idx - 1];
        }
        for k in 0..full_cells {
            if mid + k < rows {
                grid[mid + k][c] = full;
            }
        }
        if frac_idx > 0 && mid + full_cells < rows {
            grid[mid + full_cells][c] = VERTICAL_RAMP[frac_idx - 1];
        }
    }
    grid_to_strings(&grid)
}

fn grid_to_strings(grid: &[Vec<char>]) -> Vec<String> {
    grid.iter().map(|row| row.iter().collect()).collect()
}

fn peak_abs(buf: &[f32]) -> f32 {
    buf.iter().copied().fold(0.0_f32, |a, b| a.max(b.abs()))
}

fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Draw the scope into `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, scope: &Scope, theme: &Theme) {
    let border = theme.style(Role::BorderActive);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(format!(
            " scope [{src}] {win} {amp}{trig} ",
            src = scope.source.label(),
            win = scope.time_window.label(),
            amp = scope.amp_scale.label(),
            trig = if scope.trigger.enabled {
                match scope.trigger.edge {
                    TriggerEdge::Rising => " trig\u{2191}",
                    TriggerEdge::Falling => " trig\u{2193}",
                }
            } else {
                ""
            }
        ))
        .title_style(theme.style(Role::Device));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 || inner.width < 2 {
        return;
    }
    let halves = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
        .split(inner);
    let plot_w = inner.width;
    let plot_h_l = halves[0].height;
    let plot_h_r = halves[1].height;
    let (lp, rp) = scope.build_plots(plot_h_l.max(plot_h_r), plot_w);
    render_lines(frame, halves[0], &lp, theme, " L ");
    render_lines(frame, halves[1], &rp, theme, " R ");
}

fn render_lines(frame: &mut Frame<'_>, area: Rect, plot: &[String], theme: &Theme, label: &str) {
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(plot.len());
    for (i, row) in plot.iter().enumerate() {
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(2);
        if i == 0 {
            spans.push(Span::styled(
                label.to_owned(),
                theme
                    .style(Role::ForegroundDim)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(row.clone(), theme.style(Role::MeterOk)));
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn write_sine(scope: &mut Scope, freq_hz: f32, secs: f32) {
        let sr = scope.sample_rate as f32;
        let n = (sr * secs) as usize;
        for i in 0..n {
            let t = i as f32 / sr;
            let s = (2.0 * std::f32::consts::PI * freq_hz * t).sin();
            if scope.ring_l.len() == scope.capacity {
                scope.ring_l.pop_front();
            }
            scope.ring_l.push_back(s);
            if scope.ring_r.len() == scope.capacity {
                scope.ring_r.pop_front();
            }
            scope.ring_r.push_back(s);
        }
    }

    #[test]
    fn default_scope_views_master() {
        let s = Scope::new();
        assert!(matches!(s.source, ScopeSource::Master));
        assert_eq!(s.time_window, TimeWindow::Ms100);
        assert!(matches!(s.amp_scale, AmplitudeScale::Auto));
    }

    #[test]
    fn cycle_window_walks_all_four_steps() {
        let mut s = Scope::new();
        s.time_window = TimeWindow::Ms1;
        s.cycle_window();
        assert_eq!(s.time_window, TimeWindow::Ms10);
        s.cycle_window();
        assert_eq!(s.time_window, TimeWindow::Ms100);
        s.cycle_window();
        assert_eq!(s.time_window, TimeWindow::Sec1);
        s.cycle_window();
        assert_eq!(s.time_window, TimeWindow::Ms1);
    }

    #[test]
    fn switch_source_clears_window() {
        let mut s = Scope::new();
        s.ring_l.push_back(0.5);
        s.switch_source(ScopeSource::Track {
            index: 0,
            name: "drums".into(),
        });
        assert!(s.ring_l.is_empty());
    }

    #[test]
    fn build_plots_dims_match_request() {
        let mut s = Scope::new();
        write_sine(&mut s, 440.0, 0.1);
        let (lp, rp) = s.build_plots(8, 40);
        assert_eq!(lp.len(), 8);
        assert_eq!(rp.len(), 8);
        for row in &lp {
            assert_eq!(row.chars().count(), 40);
        }
    }

    #[test]
    fn sine_has_nonzero_peak_columns() {
        let mut s = Scope::new();
        write_sine(&mut s, 440.0, 0.05);
        let (lp, _) = s.build_plots(8, 40);
        // At least one column should have ink in it.
        let inky = lp.iter().any(|row| row.chars().any(|c| c != ' '));
        assert!(inky, "expected sine to leave visible block characters");
    }

    #[test]
    fn fixed_dbfs_clamps_loud_signal() {
        let mut s = Scope::new();
        s.amp_scale = AmplitudeScale::FixedDbfs(-20.0);
        // Push a constant 1.0; with -20 dBFS the column should be
        // saturated at the top of the ramp.
        for _ in 0..1024 {
            s.ring_l.push_back(1.0);
            s.ring_r.push_back(1.0);
        }
        let (lp, _) = s.build_plots(8, 16);
        // Top row should hold the densest ramp glyph in at least one
        // column.
        let top = &lp[0];
        assert!(
            top.chars()
                .any(|c| c == VERTICAL_RAMP[VERTICAL_RAMP.len() - 1]),
            "expected saturated column at top, got `{top}`",
        );
    }

    #[test]
    fn trigger_aligns_sine_zero_crossing() {
        let mut s = Scope::new();
        s.trigger.enabled = true;
        s.trigger.edge = TriggerEdge::Rising;
        write_sine(&mut s, 100.0, 0.02);
        let l_window = window_at_end(&s.ring_l, s.window_samples());
        let (shifted, _) = apply_trigger(l_window.clone(), l_window, 32, s.trigger);
        // After triggering, the first sample should be at or just
        // above the threshold and rising.
        assert!(shifted.len() >= 2);
        assert!(shifted[0] > 0.0 || shifted[1] > shifted[0]);
    }

    #[test]
    fn drain_appends_interleaved_samples_to_correct_rings() {
        use ringbuf::traits::Producer;
        let rb = ringbuf::HeapRb::<f32>::new(16);
        let (mut prod, cons) = ringbuf::traits::Split::split(rb);
        let mut s = Scope::new();
        s.set_master_consumer(cons);
        // Push 4 interleaved samples: L=1, R=2, L=3, R=4.
        for v in [1.0, 2.0, 3.0, 4.0] {
            let _ = prod.try_push(v);
        }
        s.drain();
        assert_eq!(s.ring_len_l(), 2);
        assert_eq!(s.ring_len_r(), 2);
        assert_eq!(s.ring_l.front().copied(), Some(1.0));
        assert_eq!(s.ring_l.back().copied(), Some(3.0));
        assert_eq!(s.ring_r.front().copied(), Some(2.0));
        assert_eq!(s.ring_r.back().copied(), Some(4.0));
    }

    #[test]
    fn draw_smoke_renders_without_panic() {
        let mut term = Terminal::new(TestBackend::new(60, 12)).unwrap();
        let mut scope = Scope::new();
        write_sine(&mut scope, 440.0, 0.1);
        let theme = Theme::default();
        term.draw(|f| {
            draw(f, f.area(), &scope, &theme);
        })
        .unwrap();
        let buf = term.backend().buffer().clone();
        let text = buf_to_string(&buf);
        assert!(text.contains("scope"));
    }

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }
}
