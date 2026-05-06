//! Per-position groove offset templates for
//! [`neume_lens::apply_groove_template`].
//!
//! Each template is a [`neume_lens::GrooveTemplate`] with paired
//! 16-position timing and velocity offset slices. These constants
//! pin the *numerical* overlay; descriptive groove-feature recipes
//! live in `neume_genres::groove` (when ported) and are a separate
//! abstraction layer.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_lens::GrooveTemplate;

const AMBIENT_TIMING: [i32; 16] = [0, 0, -1, 0, 0, 0, 1, 0, 0, 0, -1, 0, 0, 0, 1, 0];
const AMBIENT_VELOCITY: [i32; 16] = [3, -2, 0, -3, 1, -2, 0, -3, 2, -2, 0, -3, 1, -2, 0, -4];

const DEEP_TECH_TIMING: [i32; 16] = [0, 0, -3, 0, 0, 0, 4, 0, 0, 0, -3, 0, 0, 0, 5, 0];
const DEEP_TECH_VELOCITY: [i32; 16] = [8, -5, 0, -8, 4, -5, 0, -8, 6, -5, 0, -8, 3, -5, 0, -10];

const ROMANIAN_TIMING: [i32; 16] = [0, 0, -5, 2, 0, 0, 3, 0, 0, 0, -5, 2, 0, 0, 4, 0];
const ROMANIAN_VELOCITY: [i32; 16] = [10, -6, 2, -10, 5, -6, 0, -8, 8, -6, 2, -10, 4, -6, 0, -8];

/// Lookup table from template name to [`GrooveTemplate`].
///
/// The legacy Python implementation exposed `GROOVE_AMBIENT`,
/// `GROOVE_DEEP_TECH`, and `GROOVE_ROMANIAN` as separate
/// constants plus a `GROOVE_TEMPLATES` dict; here the registry is
/// the single canonical surface and the legacy individual names
/// are key strings.
pub static GROOVE_TEMPLATES: LazyLock<HashMap<&'static str, GrooveTemplate>> =
    LazyLock::new(|| {
        let mut m = HashMap::new();
        m.insert(
            "ambient",
            GrooveTemplate::new(AMBIENT_TIMING.to_vec(), AMBIENT_VELOCITY.to_vec())
                .expect("ambient template lengths match"),
        );
        m.insert(
            "deep_tech",
            GrooveTemplate::new(DEEP_TECH_TIMING.to_vec(), DEEP_TECH_VELOCITY.to_vec())
                .expect("deep_tech template lengths match"),
        );
        m.insert(
            "romanian",
            GrooveTemplate::new(ROMANIAN_TIMING.to_vec(), ROMANIAN_VELOCITY.to_vec())
                .expect("romanian template lengths match"),
        );
        m
    });

/// Look up a [`GrooveTemplate`] by name; returns `None` if `name` is
/// not registered.
pub fn groove_template(name: &str) -> Option<&'static GrooveTemplate> {
    GROOVE_TEMPLATES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_named_templates_are_registered() {
        assert_eq!(GROOVE_TEMPLATES.len(), 3);
        assert!(groove_template("ambient").is_some());
        assert!(groove_template("deep_tech").is_some());
        assert!(groove_template("romanian").is_some());
    }

    #[test]
    fn missing_name_returns_none() {
        assert!(groove_template("does-not-exist").is_none());
    }

    #[test]
    fn deep_tech_template_has_sixteen_positions() {
        let t = groove_template("deep_tech").unwrap();
        assert_eq!(t.timing.len(), 16);
        assert_eq!(t.velocity.len(), 16);
    }
}
