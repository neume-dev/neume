//! Stable inspection views for executable tradition registries.
//!
//! Command surfaces use explicit punctuation and role-scheme namespaces, so a
//! name shared with a genre or a feature recipe remains unambiguous.

use neume_pattern_transform::RoleRule;
use serde_json::{Value, json};

use crate::{PUNCTUATIONS, ROLE_SCHEMES, role_scheme_operation};

/// Sorted punctuation registry names.
#[must_use]
pub fn punctuation_names() -> Vec<&'static str> {
    let mut names = PUNCTUATIONS.keys().copied().collect::<Vec<_>>();
    names.sort_unstable();
    names
}

/// JSON inspection view of a named punctuation.
#[must_use]
pub fn punctuation_view(name: &str) -> Option<Value> {
    let punctuation = PUNCTUATIONS.get(name)?;
    Some(json!({
        "namespace": "punctuation",
        "name": name,
        "cycle": punctuation.cycle,
        "scope": punctuation.scope.as_ref().map(|scope| json!({
            "tradition": scope.tradition,
            "sources": scope.sources,
            "modeling_limits": scope.modeling_limits,
        })),
        "strokes": punctuation.strokes.iter().map(|stroke| json!({
            "phase": stroke.phase,
            "level": stroke.level,
            "stroke": stroke.stroke,
            "velocity": stroke.velocity,
        })).collect::<Vec<_>>(),
    }))
}

/// Sorted ensemble role-scheme registry names.
#[must_use]
pub fn role_scheme_names() -> Vec<&'static str> {
    let mut names = ROLE_SCHEMES.keys().copied().collect::<Vec<_>>();
    names.sort_unstable();
    names
}

/// JSON inspection view of a named ensemble role scheme.
#[must_use]
pub fn role_scheme_view(name: &str) -> Option<Value> {
    let scheme = ROLE_SCHEMES.get(name)?;
    let operation = role_scheme_operation(name)?;
    Some(json!({
        "namespace": "role_scheme",
        "name": name,
        "operad": {
            "arity": operation.arity(),
            "role_paths": operation.role_paths(),
        },
        "cycle": &scheme.cycle,
        "roles": scheme.roles.iter().map(|role| json!({
            "name": role.name,
            "phases": role.phases,
            "rule": role_rule_view(&role.rule),
        })).collect::<Vec<_>>(),
    }))
}

fn role_rule_view(rule: &RoleRule) -> Value {
    match rule {
        RoleRule::ComplementPhases => json!({ "kind": "complement_phases" }),
        RoleRule::OffsetCopy { phase_offset } => json!({
            "kind": "offset_copy",
            "phase_offset": phase_offset,
        }),
        RoleRule::NeighborPitch { degree_steps } => json!({
            "kind": "neighbor_pitch",
            "degree_steps": degree_steps,
        }),
        RoleRule::Answer {
            delay_phases,
            transform,
        } => json!({
            "kind": "answer",
            "delay_phases": delay_phases,
            "transform": role_rule_view(transform),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted_and_namespace_specific() {
        let punctuation = punctuation_names();
        assert!(punctuation.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(punctuation.contains(&"theka_teental"));

        let schemes = role_scheme_names();
        assert!(schemes.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(schemes.contains(&"kotekan_polos_sangsih"));
    }

    #[test]
    fn views_carry_explicit_namespaces() {
        assert_eq!(
            punctuation_view("theka_teental").unwrap()["namespace"],
            "punctuation"
        );
        assert_eq!(
            punctuation_view("iqa_maqsum").unwrap()["scope"]["tradition"],
            "Arabic iqa"
        );
        assert_eq!(
            role_scheme_view("kotekan_polos_sangsih").unwrap()["namespace"],
            "role_scheme"
        );
    }
}
