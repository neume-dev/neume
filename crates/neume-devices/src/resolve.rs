//! Capability projection: pick the [`CapabilitySet`] active for a
//! detected firmware version.

use crate::profile::{CapabilitySet, FirmwareTuple};

/// Detected firmware version reported by a device's UDI reply.
pub type Firmware = FirmwareTuple;

/// Return the [`CapabilitySet`] whose `[firmware_min, firmware_max]`
/// window contains `version`. When several windows match, the
/// narrowest (highest `firmware_min`) wins; when nothing matches,
/// returns `None`.
pub fn resolve_capabilities(
    sets: &[CapabilitySet],
    version: Firmware,
) -> Option<&CapabilitySet> {
    let mut best: Option<&CapabilitySet> = None;
    for set in sets {
        if version < set.firmware_min {
            continue;
        }
        if let Some(max) = set.firmware_max {
            if version > max {
                continue;
            }
        }
        match best {
            None => best = Some(set),
            Some(b) if set.firmware_min > b.firmware_min => best = Some(set),
            _ => {}
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(min: Firmware, max: Option<Firmware>) -> CapabilitySet {
        CapabilitySet {
            firmware_min: min,
            firmware_max: max,
            ..Default::default()
        }
    }

    #[test]
    fn unbounded_set_matches_anything_at_or_above_min() {
        let sets = vec![band([1, 0, 0, 0], None)];
        assert!(resolve_capabilities(&sets, [1, 5, 0, 0]).is_some());
        assert!(resolve_capabilities(&sets, [0, 9, 0, 0]).is_none());
    }

    #[test]
    fn narrowest_window_wins_when_two_match() {
        let sets = vec![band([0, 0, 0, 0], None), band([2, 0, 0, 0], None)];
        let resolved = resolve_capabilities(&sets, [3, 0, 0, 0]).unwrap();
        assert_eq!(resolved.firmware_min, [2, 0, 0, 0]);
    }

    #[test]
    fn upper_bound_excludes_higher_versions() {
        let sets = vec![band([0, 0, 0, 0], Some([1, 9, 0, 0]))];
        assert!(resolve_capabilities(&sets, [1, 5, 0, 0]).is_some());
        assert!(resolve_capabilities(&sets, [2, 0, 0, 0]).is_none());
    }
}
