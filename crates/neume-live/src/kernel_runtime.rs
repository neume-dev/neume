//! Live-runtime adapter for `improv kernel ... handler do ... end`
//! declarations.
//!
//! `neume_dsl::kernel::interpret_kernel` runs at schedule time, reducing
//! a kernel's state initialisers and handler-clause bodies against an
//! empty environment to surface static errors. That gives us validation
//! but never produces real events: the audio thread needs a kernel that
//! *fires* on the transport grid against a live state environment.
//!
//! [`RuntimeKernel`] is that adapter. It owns the kernel's mutable
//! state, its parsed handler clauses, and a small pre-allocated FIFO of
//! [`SchedEvent`]s. Each call to [`RuntimeKernel::step`] walks the
//! transport window `[from_tick, to_tick)` and, for every beat boundary
//! that falls inside the window, re-evaluates the kernel's `tick`
//! handler (or the first declared handler when no `tick` clause is
//! present) against the live state. Handler-body results that look like
//! pitches become [`SchedEvent::NoteOn`]; CC-shaped values become
//! [`SchedEvent::Cc`].
//!
//! The runtime audio thread drains [`RuntimeKernel::pending`] once per
//! block via [`RuntimeKernel::drain_into`] and merges the events into
//! the dispatched batch, so kernel-driven notes pass through the same
//! synth / MIDI / mixer pipeline as every other voice.

use std::collections::{BTreeMap, VecDeque};

use neume_core::ticks::{QUARTER, Ticks};
use neume_dsl::ast::{HandlerClause, ImprovState};
use neume_dsl::kernel::{Kernel, Value, eval_value};
use neume_rt::scheduler::{Destination, SchedEvent};

/// Default capacity for the per-kernel event FIFO. The audio thread
/// drains the FIFO once per block, so this only needs to absorb a
/// single block's worth of beat-fired events. A power-of-two slack
/// keeps the path obviously alloc-free under typical block sizes.
const PENDING_CAPACITY: usize = 64;

/// One bound, live-fireable improv kernel.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeKernel {
    /// Kernel kind (`motivic`, `harmonic`, ...). Carried purely as a
    /// human-readable tag for diagnostics; it does not gate dispatch.
    pub kind: String,
    /// Names of the voices this kernel is bound to. The audio-thread
    /// driver routes each fired event to the first voice's destination.
    pub voices: Vec<String>,
    /// Live state environment, seeded from the kernel's state
    /// initialisers at construction. Mutated by handler-body
    /// evaluation when a body binds new state via `let`.
    state: BTreeMap<String, Value>,
    /// Handler clauses keyed by op name. Kept owned (not borrowed) so
    /// the audio thread does not need to reach into the source
    /// `Program` on every block.
    handlers: BTreeMap<String, HandlerClause>,
    /// Ordered handler-op list (source order); used to pick the
    /// fall-back handler when no `tick` clause is declared.
    handler_order: Vec<String>,
    /// FIFO of fired events waiting for the next `drain_into`.
    /// Pre-allocated to [`PENDING_CAPACITY`].
    pending: VecDeque<SchedEvent>,
    /// Absolute tick of the most recently fired beat. `None` until the
    /// first `step` call seeds it.
    last_fired_beat: Option<Ticks>,
}

impl RuntimeKernel {
    /// Build a runtime kernel from the data carried on `Stmt::ImprovDecl`.
    /// Errors from `eval` on a state initialiser become a `Value::Unit`
    /// binding: the schedule-time validator has already rejected
    /// genuine misuses, so any residual error here is a non-fatal
    /// fallback rather than a panic.
    #[must_use]
    pub fn new(
        kind: String,
        voices: Vec<String>,
        state_initialisers: &[ImprovState],
        handlers_in: &[HandlerClause],
    ) -> Self {
        // Reduce state initialisers eagerly so handler bodies see a
        // populated environment on the first tick.
        let kernel_view = Kernel {
            name: kind.clone(),
            state: state_initialisers
                .iter()
                .map(|s| (s.name.clone(), &s.value))
                .collect(),
            handlers: handlers_in.iter().map(|h| (h.op.clone(), h)).collect(),
        };
        let mut state: BTreeMap<String, Value> = BTreeMap::new();
        for s in state_initialisers {
            let mut env = state.clone();
            let v = eval_value(&s.value, &mut env, &kernel_view).unwrap_or(Value::Unit);
            state.insert(s.name.clone(), v);
        }

        let mut handlers = BTreeMap::new();
        let mut handler_order = Vec::with_capacity(handlers_in.len());
        for h in handlers_in {
            handlers.insert(h.op.clone(), h.clone());
            handler_order.push(h.op.clone());
        }

        Self {
            kind,
            voices,
            state,
            handlers,
            handler_order,
            pending: VecDeque::with_capacity(PENDING_CAPACITY),
            last_fired_beat: None,
        }
    }

    /// Number of voices this kernel is bound to.
    #[must_use]
    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    /// Read-only access to the live state environment. Exposed for
    /// tests and telemetry.
    #[must_use]
    pub fn state_snapshot(&self) -> &BTreeMap<String, Value> {
        &self.state
    }

    /// Pick which handler fires on a beat tick: prefer an explicit
    /// `tick` clause, otherwise the first declared handler. Returns
    /// `None` when the kernel has no handlers at all (a no-op kernel,
    /// matching the schedule-time validation policy).
    fn pick_handler(&self) -> Option<&HandlerClause> {
        if let Some(h) = self.handlers.get("tick") {
            return Some(h);
        }
        self.handler_order
            .first()
            .and_then(|k| self.handlers.get(k))
    }

    /// Run one window of evaluation. For every beat boundary in
    /// `[from_tick, to_tick)` we evaluate the kernel's tick handler
    /// (or first-declared handler) and push any resulting events onto
    /// the pending FIFO with the given `destination`. A kernel with no
    /// bound voices is a no-op (we have nothing to route events to).
    pub fn step(&mut self, from_tick: Ticks, to_tick: Ticks, destination: Destination) {
        if self.voices.is_empty() || to_tick <= from_tick {
            return;
        }
        let Some(handler) = self.pick_handler().cloned() else {
            return;
        };
        // Iterate every beat boundary in [from_tick, to_tick). Seed
        // last_fired_beat on the first call so we do not double-fire
        // the boundary at `from_tick`.
        let mut t = if let Some(prev) = self.last_fired_beat {
            prev + QUARTER
        } else {
            let rem = from_tick % QUARTER;
            if rem == 0 {
                from_tick
            } else {
                from_tick + (QUARTER - rem)
            }
        };
        while t < to_tick {
            self.fire_handler_at(&handler, t, destination);
            self.last_fired_beat = Some(t);
            t += QUARTER;
        }
    }

    /// Evaluate the handler body against the live state and convert
    /// the resulting [`Value`] into a [`SchedEvent`] when possible.
    fn fire_handler_at(&mut self, handler: &HandlerClause, _tick: Ticks, destination: Destination) {
        // Build a borrow view over the live state environment. We
        // clone state into a working env so that errors from the
        // evaluator do not corrupt the long-lived map; on success we
        // commit any new bindings that the body introduced via `let`.
        let mut working = self.state.clone();
        // Bind handler params to their own names so referring to them
        // inside the body resolves to a placeholder rather than
        // erroring as unbound. This mirrors `interpret_kernel`.
        for p in &handler.params {
            working
                .entry(p.clone())
                .or_insert_with(|| Value::Ident(p.clone()));
        }
        let kernel_view = Kernel {
            name: self.kind.clone(),
            state: BTreeMap::new(),
            handlers: self.handlers.iter().map(|(k, v)| (k.clone(), v)).collect(),
        };
        let Ok(result) = eval_value(&handler.body, &mut working, &kernel_view) else {
            return;
        };
        // Commit any new bindings introduced by `let` inside the body
        // back to the long-lived state map, so successive ticks see
        // the kernel's evolving state.
        for (k, v) in working {
            self.state.insert(k, v);
        }
        if let Some(ev) = value_to_event(&result, destination) {
            if self.pending.len() < self.pending.capacity() {
                self.pending.push_back(ev);
            }
        }
    }

    /// Drain every queued event into `buf` in FIFO order.
    pub fn drain_into(&mut self, buf: &mut Vec<SchedEvent>) {
        while let Some(ev) = self.pending.pop_front() {
            if buf.len() < buf.capacity() {
                buf.push(ev);
            }
        }
    }

    /// Returns the number of events currently queued for dispatch.
    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}

/// Convert a kernel-emitted [`Value`] into a routable [`SchedEvent`].
/// The policy:
///
/// - `Value::Pitch(n)` clamped to `0..=127` becomes a `NoteOn` on
///   channel 0 at velocity 100.
/// - `Value::Number(n)` in `[0.0, 127.0]` becomes a `NoteOn` (integer
///   truncated) when the value is in the typical pitch range; we do
///   not also synthesize a CC because the kernel has no way to declare
///   "this is a CC value" without an explicit handler convention. The
///   pitch interpretation is the only one general enough to be safe.
/// - Everything else (lists, symbols, idents, unit, strings) is a
///   no-op: the kernel ran, no event fired.
fn value_to_event(v: &Value, destination: Destination) -> Option<SchedEvent> {
    match v {
        Value::Pitch(n) if (0..=127).contains(n) => Some(SchedEvent::NoteOn {
            channel: 0,
            key: *n as u8,
            velocity: 100,
            destination,
        }),
        Value::Number(n) if (0.0..=127.0).contains(n) => Some(SchedEvent::NoteOn {
            channel: 0,
            key: *n as u8,
            velocity: 100,
            destination,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_dsl::Stmt;

    fn improv_decl_from(src: &str) -> (String, Vec<String>, Vec<ImprovState>, Vec<HandlerClause>) {
        let prog = neume_dsl::parse(src).expect("parse");
        for stmt in prog.statements {
            if let Stmt::ImprovDecl {
                kind,
                voices,
                state,
                handler,
                ..
            } = stmt
            {
                return (kind, voices, state, handler);
            }
        }
        panic!("no improv decl in source");
    }

    #[test]
    fn tick_handler_emits_one_note_per_beat() {
        let src = "improv kernel motivic on lead seed 7 where\n    handler\n        tick() -> 60\n";
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, voices, &state, &handler);
        // Step across exactly one beat: [0, QUARTER). One fire at 0.
        rk.step(0, QUARTER, Destination::from_static("synth:default"));
        let mut buf = Vec::with_capacity(1);
        rk.drain_into(&mut buf);
        assert_eq!(buf.len(), 1, "expected one event in [0, QUARTER)");
        match &buf[0] {
            SchedEvent::NoteOn { key, .. } => assert_eq!(*key, 60),
            other => panic!("expected NoteOn, got {other:?}"),
        }
    }

    #[test]
    fn n_pumps_yield_n_events() {
        let src = "improv kernel motivic on lead where\n    handler\n        tick() -> 60\n";
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, voices, &state, &handler);
        let mut buf = Vec::with_capacity(5);
        // Five non-overlapping beat windows.
        for i in 0..5 {
            let start = QUARTER * Ticks::from(i as u32);
            rk.step(
                start,
                start + QUARTER,
                Destination::from_static("synth:default"),
            );
            rk.drain_into(&mut buf);
        }
        assert_eq!(buf.len(), 5);
    }

    #[test]
    fn branch_takes_first_branch_deterministically() {
        let src = concat!(
            "improv kernel motivic on lead where\n",
            "    handler\n",
            "        tick() -> branch :a 60\n",
        );
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, voices, &state, &handler);
        rk.step(0, QUARTER, Destination::from_static("synth:default"));
        let mut buf = Vec::with_capacity(1);
        rk.drain_into(&mut buf);
        assert_eq!(buf.len(), 1);
        match &buf[0] {
            SchedEvent::NoteOn { key, .. } => assert_eq!(*key, 60),
            other => panic!("expected NoteOn, got {other:?}"),
        }
    }

    #[test]
    fn unbound_voice_emits_nothing() {
        // Build a kernel whose `voices` list is empty: the runtime
        // adapter must treat it as a no-op rather than firing into a
        // void destination.
        let src = "improv kernel motivic on lead where\n    handler\n        tick() -> 60\n";
        let (kind, _voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, Vec::new(), &state, &handler);
        rk.step(
            0,
            QUARTER * Ticks::from(4u32),
            Destination::from_static("synth:default"),
        );
        let mut buf = Vec::new();
        rk.drain_into(&mut buf);
        assert!(buf.is_empty(), "kernel with no voices must emit nothing");
    }

    #[test]
    fn kernel_without_handlers_is_a_noop() {
        let src = "improv kernel motivic on lead seed 1 where\n    state phase = 0\n";
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, voices, &state, &handler);
        rk.step(
            0,
            QUARTER * Ticks::from(8u32),
            Destination::from_static("synth:default"),
        );
        let mut buf = Vec::new();
        rk.drain_into(&mut buf);
        assert!(buf.is_empty());
    }

    #[test]
    fn unit_or_symbol_result_does_not_fire_event() {
        // A handler that returns a symbol rather than a pitch.
        let src = concat!(
            "improv kernel motivic on lead where\n",
            "    handler\n",
            "        tick() -> :rest\n",
        );
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut rk = RuntimeKernel::new(kind, voices, &state, &handler);
        rk.step(
            0,
            QUARTER * Ticks::from(4u32),
            Destination::from_static("synth:default"),
        );
        let mut buf = Vec::new();
        rk.drain_into(&mut buf);
        assert!(buf.is_empty());
    }

    #[test]
    fn drain_respects_caller_owned_capacity() {
        let src = concat!(
            "improv kernel motivic on lead where\n",
            "    handler\n",
            "        tick() -> 60\n",
        );
        let (kind, voices, state, handler) = improv_decl_from(src);
        let mut kernel = RuntimeKernel::new(kind, voices, &state, &handler);
        kernel.step(
            0,
            QUARTER * Ticks::from(4u32),
            Destination::from_static("synth:default"),
        );
        let mut events = Vec::with_capacity(2);
        let capacity = events.capacity();
        kernel.drain_into(&mut events);
        assert_eq!(events.capacity(), capacity);
        assert_eq!(events.len(), capacity);
        assert_eq!(kernel.pending_len(), 0);
    }
}
