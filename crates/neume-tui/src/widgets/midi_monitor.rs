//! Live log of dispatched MIDI / plugin events.
//!
//! The audio thread pushes a [`neume_live::MonitorEvent`] for each
//! dispatched [`neume_engine::scheduler::SchedEvent`] into a lock-free
//! ring buffer; this widget drains the matching consumer each tick
//! into a bounded `VecDeque` and renders it in industry-standard
//! inspector format:
//!
//! ```text
//! HH:MM:SS.mmm  bar.beat.tick  track          dest               event
//! 00:00:03.142  4.2.120        prophet_alto   vst3:Prophet-5 V   NoteOn  ch1  C4(60)  v=92
//! ```
//!
//! Auto-scrolls to the bottom; the user can pause to inspect (`p`),
//! clear the buffer (`c`), and filter by destination or track (`/`).

use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ringbuf::HeapCons;
use ringbuf::traits::Consumer;

use neume_core::ticks::Ticks;
use neume_engine::scheduler::SchedEvent;
use neume_live::MonitorEvent;

use crate::theme::{Role, Theme};

/// Default ring length. The brief calls for "last N (default 64)" so
/// we keep one screen of recent events available without scrolling.
pub const DEFAULT_CAPACITY: usize = 64;

/// UI-thread state for the MIDI monitor.
pub struct MidiMonitor {
    consumer: Option<HeapCons<MonitorEvent>>,
    /// Bounded rolling buffer of recently-dispatched events.
    pub events: VecDeque<MonitorEvent>,
    /// Maximum number of events retained.
    pub capacity: usize,
    /// `true` while the user is inspecting; new events are still
    /// drained from the ring into a side buffer that flushes on
    /// unpause so a long pause does not stall the audio thread's
    /// producer.
    pub paused: bool,
    /// Pending events accumulated while paused.
    paused_buffer: VecDeque<MonitorEvent>,
    /// Optional substring filter applied to the destination or track
    /// name. Empty filter passes everything.
    pub filter: String,
    /// PPQ used to decompose ticks into bar.beat.tick. Tracks the
    /// runtime's transport snapshot.
    pub ppq: u32,
    /// Beats per bar (numerator of the time signature).
    pub beats_per_bar: u32,
}

impl Default for MidiMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiMonitor {
    /// Fresh monitor with the default 64-event capacity and no
    /// installed consumer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            consumer: None,
            events: VecDeque::with_capacity(DEFAULT_CAPACITY),
            capacity: DEFAULT_CAPACITY,
            paused: false,
            paused_buffer: VecDeque::new(),
            filter: String::new(),
            ppq: neume_engine::DEFAULT_PPQ,
            beats_per_bar: 4,
        }
    }

    /// Install the event-tap consumer.
    pub fn set_consumer(&mut self, cons: HeapCons<MonitorEvent>) {
        self.consumer = Some(cons);
    }

    /// Drain every event the audio thread has produced since the last
    /// call, respecting the configured capacity and pause state.
    pub fn drain(&mut self) {
        let Some(cons) = self.consumer.as_mut() else {
            return;
        };
        let target: &mut VecDeque<MonitorEvent> = if self.paused {
            &mut self.paused_buffer
        } else {
            &mut self.events
        };
        while let Some(ev) = cons.try_pop() {
            if target.len() >= self.capacity {
                target.pop_front();
            }
            target.push_back(ev);
        }
    }

    /// Toggle pause. Unpausing flushes any events buffered during the
    /// pause into the main ring.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        if !self.paused {
            while let Some(ev) = self.paused_buffer.pop_front() {
                if self.events.len() >= self.capacity {
                    self.events.pop_front();
                }
                self.events.push_back(ev);
            }
        }
    }

    /// Clear the visible buffer (and any paused-side buffer).
    pub fn clear(&mut self) {
        self.events.clear();
        self.paused_buffer.clear();
    }

    /// Set the destination / track filter substring; empty means
    /// "match everything".
    pub fn set_filter(&mut self, filter: impl Into<String>) {
        self.filter = filter.into();
    }

    /// Update the meter / PPQ used to decompose ticks for the
    /// `bar.beat.tick` column.
    pub fn set_meter(&mut self, ppq: u32, beats_per_bar: u32) {
        self.ppq = ppq.max(1);
        self.beats_per_bar = beats_per_bar.max(1);
    }

    /// Iterate visible events after applying the filter.
    pub fn visible(&self) -> impl Iterator<Item = &MonitorEvent> {
        let needle = self.filter.clone();
        self.events.iter().filter(move |ev| {
            if needle.is_empty() {
                true
            } else {
                fuzzy_match(&needle, &ev.destination) || fuzzy_match(&needle, &ev.source_name)
            }
        })
    }
}

/// Levenshtein-tolerant substring match: case-insensitive substring,
/// then fall back to a Levenshtein distance of at most one character
/// per four needle characters. Matches the brief's "Levenshtein"
/// requirement without pulling in a separate fuzzy crate.
fn fuzzy_match(needle: &str, hay: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let n = needle.to_lowercase();
    let h = hay.to_lowercase();
    if h.contains(&n) {
        return true;
    }
    let allow = (n.len() / 4).max(1);
    levenshtein(&n, &h) <= allow + h.len().saturating_sub(n.len())
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut cur: Vec<usize> = vec![0; n + 1];
    for i in 1..=m {
        cur[0] = i;
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[n]
}

/// Format `tick` as `bar.beat.sub` (1-based bar / beat, 0-based sub).
#[must_use]
pub fn format_bar_beat(tick: Ticks, ppq: u32, beats_per_bar: u32) -> String {
    let raw = tick.max(0) as u64;
    let ppq = u64::from(ppq.max(1));
    let bpb = u64::from(beats_per_bar.max(1));
    let total_beats = raw / ppq;
    let sub = raw % ppq;
    let bar = total_beats / bpb + 1;
    let beat = (total_beats % bpb) as u32 + 1;
    format!("{bar}.{beat}.{sub:03}")
}

/// Format a wall-clock instant as `HH:MM:SS.mmm` in the local-day
/// frame (we use seconds-since-epoch modulo 86400 so the column stays
/// readable regardless of timezone configuration).
#[must_use]
pub fn format_wall_clock(t: SystemTime) -> String {
    let dur = t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let total_secs = dur.as_secs();
    let secs_in_day = total_secs % 86_400;
    let h = secs_in_day / 3_600;
    let m = (secs_in_day % 3_600) / 60;
    let s = secs_in_day % 60;
    let ms = dur.subsec_millis();
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Render the payload portion of an event into the "industry MIDI
/// inspector" form (`NoteOn  ch1  C4(60)  v=92`, etc).
#[must_use]
pub fn format_event_payload(event: &SchedEvent) -> String {
    match event {
        SchedEvent::NoteOn {
            channel,
            key,
            velocity,
            ..
        } => format!(
            "NoteOn  ch{ch:<2} {name}({key})  v={vel}",
            ch = channel + 1,
            name = note_name(*key),
            key = key,
            vel = velocity,
        ),
        SchedEvent::NoteOff {
            channel,
            key,
            velocity,
            ..
        } => format!(
            "NoteOff ch{ch:<2} {name}({key})  v={vel}",
            ch = channel + 1,
            name = note_name(*key),
            key = key,
            vel = velocity,
        ),
        SchedEvent::Cc {
            channel, cc, value, ..
        } => format!(
            "CC      ch{ch:<2} {cc:>3}={value}",
            ch = channel + 1,
            cc = cc,
            value = value,
        ),
        SchedEvent::PitchBend { channel, value, .. } => format!(
            "Bend    ch{ch:<2} {value:+}",
            ch = channel + 1,
            value = value,
        ),
        SchedEvent::ChannelPressure { channel, value, .. } => format!(
            "ChAft   ch{ch:<2} v={value}",
            ch = channel + 1,
            value = value,
        ),
        SchedEvent::PolyAftertouch {
            channel,
            key,
            value,
            ..
        } => format!(
            "PolyAft ch{ch:<2} {name}({key})  v={value}",
            ch = channel + 1,
            name = note_name(*key),
            key = key,
            value = value,
        ),
        SchedEvent::ParamValue { id, value, .. } => format!("Param   id={id}  v={value:+.4}"),
        SchedEvent::Osc { address, value } => format!("OSC     {address}  {value:+.4}"),
    }
}

/// MIDI key number -> scientific pitch-class label (`C4`, `F#5`, ...).
#[must_use]
pub fn note_name(key: u8) -> String {
    const PCS: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pc = PCS[(key as usize) % 12];
    // MIDI octave convention: C-1 is key 0, C4 is key 60.
    let oct = i32::from(key) / 12 - 1;
    format!("{pc}{oct}")
}

/// Build one formatted log row (without colour) for `ev`. Used by the
/// renderer and by tests.
#[must_use]
pub fn format_row(ev: &MonitorEvent, ppq: u32, beats_per_bar: u32) -> String {
    format!(
        "{wall}  {bbt:<14} {src:<14} {dst:<18} {payload}",
        wall = format_wall_clock(ev.wall_clock),
        bbt = format_bar_beat(ev.tick, ppq, beats_per_bar),
        src = truncate(&ev.source_name, 14),
        dst = truncate(
            if ev.destination.is_empty() {
                "-"
            } else {
                &ev.destination
            },
            18
        ),
        payload = format_event_payload(&ev.event),
    )
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
        out.push('\u{2026}');
        out
    }
}

/// Draw the monitor into `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, monitor: &MidiMonitor, theme: &Theme) {
    let border = theme.style(Role::BorderActive);
    let title = if monitor.paused {
        format!(
            " midi monitor [paused, {n} buffered] filter:`{f}` ",
            n = monitor.paused_buffer.len(),
            f = monitor.filter,
        )
    } else {
        format!(
            " midi monitor [{n}/{cap}] filter:`{f}` ",
            n = monitor.events.len(),
            cap = monitor.capacity,
            f = monitor.filter,
        )
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(title)
        .title_style(theme.style(Role::Device));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }
    let header = Line::from(Span::styled(
        "HH:MM:SS.mmm  bar.beat.tick  track          dest               event".to_owned(),
        theme.style(Role::ForegroundDim),
    ));
    let mut lines: Vec<Line<'static>> = vec![header];
    let body_height = (inner.height as usize).saturating_sub(1);
    let visible: Vec<&MonitorEvent> = monitor.visible().collect();
    let start = visible.len().saturating_sub(body_height);
    for ev in &visible[start..] {
        let row = format_row(ev, monitor.ppq, monitor.beats_per_bar);
        let role = row_role(&ev.event);
        lines.push(Line::from(Span::styled(row, theme.style(role))));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn row_role(event: &SchedEvent) -> Role {
    match event {
        SchedEvent::NoteOn { .. } => Role::MeterOk,
        SchedEvent::NoteOff { .. } => Role::ForegroundDim,
        SchedEvent::Cc { .. } | SchedEvent::ParamValue { .. } => Role::Voice,
        SchedEvent::PitchBend { .. }
        | SchedEvent::ChannelPressure { .. }
        | SchedEvent::PolyAftertouch { .. } => Role::Device,
        SchedEvent::Osc { .. } => Role::MeterWarn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ringbuf::HeapRb;
    use ringbuf::traits::{Producer, Split};

    fn ev(tick: i64, dest: &str, key: u8) -> MonitorEvent {
        MonitorEvent {
            tick: Ticks::from(tick),
            frame_offset: 0,
            wall_clock: UNIX_EPOCH + Duration::from_millis(3_142),
            source_track: None,
            source_name: "drums".into(),
            destination: dest.into(),
            event: SchedEvent::NoteOn {
                channel: 0,
                key,
                velocity: 92,
                destination: dest.into(),
            },
        }
    }

    #[test]
    fn drain_appends_in_order() {
        let rb = HeapRb::<MonitorEvent>::new(8);
        let (mut prod, cons) = rb.split();
        let mut m = MidiMonitor::new();
        m.set_consumer(cons);
        let _ = prod.try_push(ev(0, "synth:default", 60));
        let _ = prod.try_push(ev(120, "synth:default", 62));
        m.drain();
        assert_eq!(m.events.len(), 2);
        assert_eq!(m.events[0].tick, 0);
        assert_eq!(m.events[1].tick, 120);
    }

    #[test]
    fn capacity_caps_buffer() {
        let rb = HeapRb::<MonitorEvent>::new(16);
        let (mut prod, cons) = rb.split();
        let mut m = MidiMonitor::new();
        m.capacity = 4;
        m.set_consumer(cons);
        for i in 0..6 {
            let _ = prod.try_push(ev(i, "synth:default", 60 + i as u8));
        }
        m.drain();
        assert_eq!(m.events.len(), 4);
        // Oldest two evicted: surviving ticks are 2..=5.
        assert_eq!(m.events[0].tick, 2);
        assert_eq!(m.events[3].tick, 5);
    }

    #[test]
    fn pause_buffers_separately_and_flushes_on_resume() {
        let rb = HeapRb::<MonitorEvent>::new(16);
        let (mut prod, cons) = rb.split();
        let mut m = MidiMonitor::new();
        m.set_consumer(cons);
        m.toggle_pause();
        for i in 0..3 {
            let _ = prod.try_push(ev(i, "synth:default", 60));
        }
        m.drain();
        assert!(m.events.is_empty());
        assert_eq!(m.paused_buffer.len(), 3);
        m.toggle_pause();
        assert!(m.paused_buffer.is_empty());
        assert_eq!(m.events.len(), 3);
    }

    #[test]
    fn clear_empties_both_buffers() {
        let mut m = MidiMonitor::new();
        m.events.push_back(ev(0, "synth:default", 60));
        m.paused_buffer.push_back(ev(1, "synth:default", 60));
        m.clear();
        assert!(m.events.is_empty());
        assert!(m.paused_buffer.is_empty());
    }

    #[test]
    fn filter_matches_destination_substring() {
        let mut m = MidiMonitor::new();
        m.events.push_back(ev(0, "synth:default", 60));
        m.events.push_back(ev(1, "vst3:Prophet-5", 64));
        m.set_filter("prophet");
        let v: Vec<i64> = m.visible().map(|e| e.tick).collect();
        assert_eq!(v, vec![1]);
    }

    #[test]
    fn filter_levenshtein_tolerates_one_typo() {
        let mut m = MidiMonitor::new();
        m.events.push_back(ev(0, "vst3:Prophet-5", 60));
        m.set_filter("prophit"); // one-edit typo
        let v: Vec<i64> = m.visible().map(|e| e.tick).collect();
        assert_eq!(v, vec![0]);
    }

    #[test]
    fn format_event_payload_note_on_matches_brief() {
        let payload = format_event_payload(&SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 92,
            destination: String::new().into(),
        });
        // Brief example: `NoteOn  ch1  C4(60)  v=92`.
        assert!(payload.contains("NoteOn"));
        assert!(payload.contains("ch1"));
        assert!(payload.contains("C4(60)"));
        assert!(payload.contains("v=92"));
    }

    #[test]
    fn format_bar_beat_at_origin() {
        let s = format_bar_beat(Ticks::from(0_i64), 480, 4);
        assert_eq!(s, "1.1.000");
    }

    #[test]
    fn format_bar_beat_mid_bar() {
        // 5.5 beats in at ppq 480 / 4-4 -> bar 2, beat 2, sub 240.
        let s = format_bar_beat(Ticks::from(480 * 5 + 240), 480, 4);
        assert_eq!(s, "2.2.240");
    }

    #[test]
    fn format_wall_clock_handles_known_instant() {
        let t = UNIX_EPOCH + Duration::from_millis(3_142);
        let s = format_wall_clock(t);
        assert_eq!(s, "00:00:03.142");
    }

    #[test]
    fn note_name_known_keys() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(69), "A4");
        assert_eq!(note_name(36), "C2");
    }

    #[test]
    fn draw_smoke_renders_events_in_order() {
        let mut term = Terminal::new(TestBackend::new(100, 8)).unwrap();
        let theme = Theme::default();
        let mut monitor = MidiMonitor::new();
        monitor.events.push_back(ev(0, "vst3:Prophet-5", 60));
        monitor.events.push_back(ev(240, "vst3:Prophet-5", 64));
        monitor.events.push_back(ev(480, "synth:default", 67));
        term.draw(|f| {
            draw(f, f.area(), &monitor, &theme);
        })
        .unwrap();
        let buf = term.backend().buffer().clone();
        let mut text = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                text.push_str(buf[(x, y)].symbol());
            }
            text.push('\n');
        }
        // Ordered presence: C4, E4, G4 must appear in that order.
        let i_c = text.find("C4(60)").expect("C4");
        let i_e = text.find("E4(64)").expect("E4");
        let i_g = text.find("G4(67)").expect("G4");
        assert!(i_c < i_e && i_e < i_g);
        assert!(text.contains("midi monitor"));
        assert!(text.contains("vst3:Prophet-5"));
    }
}
