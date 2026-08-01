//! TTY-aware stderr progress reporting shared by offline commands.

use std::io::{IsTerminal, Write as _};
use std::time::Instant;

/// Bounded progress output for one offline render.
pub(crate) struct ProgressReporter {
    label: &'static str,
    quiet: bool,
    verbose: bool,
    tty: bool,
    sample_rate: u64,
    last_verbose_frame: u64,
    started: Instant,
}

impl ProgressReporter {
    pub(crate) fn new(label: &'static str, quiet: bool, verbose: bool, sample_rate: u32) -> Self {
        Self {
            label,
            quiet,
            verbose,
            tty: std::io::stderr().is_terminal() && crate::diagnostic::permits_terminal_animation(),
            sample_rate: u64::from(sample_rate).max(1),
            last_verbose_frame: 0,
            started: Instant::now(),
        }
    }

    pub(crate) fn update(&mut self, done: u64, total: u64) {
        if self.quiet || (!self.tty && !self.verbose) {
            return;
        }
        let percent = if total == 0 {
            100.0
        } else {
            done as f64 * 100.0 / total as f64
        };
        let elapsed = self.started.elapsed().as_secs_f32();
        if self.verbose {
            if done != total && done.saturating_sub(self.last_verbose_frame) < self.sample_rate {
                return;
            }
            self.last_verbose_frame = done;
            crate::DiagnosticEmitter::current().status(
                "offline_progress",
                format!(
                    "{}: {:6.2}% ({done}/{total} frames, {elapsed:.1}s)",
                    self.label, percent
                ),
            );
        } else {
            eprint!(
                "\r{}: {:6.2}% ({done}/{total} frames, {elapsed:.1}s)",
                self.label, percent
            );
            let _ = std::io::stderr().flush();
            if done == total {
                eprintln!();
            }
        }
    }
}
