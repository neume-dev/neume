//! Theory-layer checks driven from the schedule.
//!
//! Three jobs:
//!
//! 1. [`check_theory_decls`] walks every `Stmt::TheoryDecl` and
//!    confirms the referenced recipe is in some `neume-genres`
//!    registry (pitch / rhythm / form / motif / interaction /
//!    timbre / space / control / groove) or in an owning musical package.
//!    Unknown recipes surface as [`crate::ScheduleError::UnknownRecipe`].
//! 2. [`check_module_pushouts`] walks every `Stmt::ModuleDecl`
//!    whose `extends` list is non-empty. For each parent pair we
//!    compute the panproto-gat pushout `colimit_by_name(parent_a,
//!    parent_b, shared)` with the shared theory taken from the
//!    parents' common name; failure surfaces as
//!    [`crate::ScheduleError::ModulePushoutFailed`].
//! 3. [`check_program_theory`] builds the program's full theory via
//!    [`crate::theory::theory`] and runs `panproto_gat::check_model`
//!    on the empty model to catch sort / op / equation errors at
//!    parse time. Violations surface as
//!    [`crate::ScheduleError::TheoryCheckFailed`].
//!
//! Each function returns `Ok(())` on success and a `ScheduleError`
//! on the first violation found; the caller decides whether to
//! abort the whole schedule or just report.

use neume_recipe::instances::neume_genre_section_merge::{NeumeGenre, NeumeGenreSectionMerge};
use neume_recipe::laws::BundleSectionMerge;
use panproto_gat::{Model, Theory, check_model, colimit_by_name};

use crate::ast::{Program, Stmt};
use crate::schedule::ScheduleError;
use crate::theory::theory as build_theory;

/// Confirm every `theory axis : recipe` declaration's recipe name
/// resolves in the matching `neume-genres` registry.
pub fn check_theory_decls(prog: &Program) -> Result<(), ScheduleError> {
    for stmt in &prog.statements {
        if let Stmt::TheoryDecl { axis, value, .. } = stmt {
            let recipe = recipe_name_from_expr(value);
            if recipe.is_empty() {
                continue;
            }
            let resolved = match axis.as_str() {
                "pitch" => {
                    let binding = NeumeGenre {
                        pitch: Some(recipe.clone()),
                        rhythm: None,
                        space: None,
                    };
                    NeumeGenreSectionMerge::lift(&binding).is_ok()
                        || neume_genres::pitch_recipe(&recipe).is_some()
                }
                "rhythm" => neume_genres::rhythm_recipe(&recipe).is_some(),
                "form" => neume_genres::form_recipe(&recipe).is_some(),
                "motif" => neume_genres::motif_recipe(&recipe).is_some(),
                "interaction" => neume_genres::interaction_recipe(&recipe).is_some(),
                "timbre" => neume_genres::timbre_recipe(&recipe).is_some(),
                "space" => neume_genres::space_recipe(&recipe).is_some(),
                "control" => neume_genres::control_recipe(&recipe).is_some(),
                "groove" => neume_genres::groove_recipe(&recipe).is_some(),
                "tonal_progression" => neume_tonal::tonal_progression_recipe(&recipe).is_some(),
                _ => true, // Unknown axis: accept conservatively.
            };
            if !resolved {
                return Err(ScheduleError::UnknownRecipe {
                    axis: axis.clone(),
                    recipe,
                    span: value.span(),
                });
            }
        }
    }
    Ok(())
}

/// Compute the panproto pushout for every `module name extends ...`
/// in the program. The shared theory is taken from the first parent
/// the child shares with another parent; when there is only one
/// parent we collapse the colimit to that parent (no-op).
pub fn check_module_pushouts(prog: &Program) -> Result<(), ScheduleError> {
    // Build a theory per module so we can pushout parents pairwise.
    let mut theories_by_module: std::collections::HashMap<String, Theory> =
        std::collections::HashMap::new();
    for stmt in &prog.statements {
        if let Stmt::ModuleDecl { name, .. } = stmt {
            // Synthesize a single-statement program to get the
            // module's own theory contribution.
            let one_stmt_prog = Program {
                statements: vec![stmt.clone()],
            };
            theories_by_module.insert(name.clone(), build_theory(&one_stmt_prog, name));
        }
    }
    for stmt in &prog.statements {
        if let Stmt::ModuleDecl {
            name,
            extends: parents,
            ..
        } = stmt
        {
            if parents.len() < 2 {
                continue;
            }
            // Compute the cumulative pushout: ((p0 + p1) + p2) + ...
            // sharing the empty theory. Empty-shared pushout is the
            // disjoint sum, which is the right semantics for
            // unrelated parent modules.
            let shared = Theory::new("", Vec::new(), Vec::new(), Vec::new());
            let mut accumulator: Option<Theory> = None;
            for parent in parents {
                let pt = theories_by_module.get(parent).cloned().unwrap_or_else(|| {
                    Theory::new(parent.as_str(), Vec::new(), Vec::new(), Vec::new())
                });
                accumulator = Some(match accumulator {
                    None => pt,
                    Some(acc) => colimit_by_name(&acc, &pt, &shared).map_err(|e| {
                        ScheduleError::ModulePushoutFailed {
                            module: name.clone(),
                            message: e.to_string(),
                        }
                    })?,
                });
            }
        }
    }
    Ok(())
}

/// Build the program's panproto theory and run `check_model` against
/// the empty model. This catches structural errors (duplicate sorts,
/// op arity mismatches, trivially unsatisfiable equations).
pub fn check_program_theory(prog: &Program, name: &str) -> Result<(), ScheduleError> {
    let theory = build_theory(prog, name);
    let model = Model::new(name);
    match check_model(&model, &theory) {
        Ok(violations) => {
            if violations.is_empty() {
                Ok(())
            } else {
                Err(ScheduleError::TheoryCheckFailed {
                    message: format!(
                        "{} equation violation(s) (e.g. {})",
                        violations.len(),
                        violations
                            .first()
                            .map(|v| format!("{v:?}"))
                            .unwrap_or_default()
                    ),
                })
            }
        }
        // An empty model leaves most equations vacuously trivially
        // satisfied; a `GatError` here means the theory itself is
        // ill-formed (e.g. an op refers to an undeclared sort).
        Err(e) => Err(ScheduleError::TheoryCheckFailed {
            message: e.to_string(),
        }),
    }
}

fn recipe_name_from_expr(e: &crate::ast::Expr) -> String {
    match e {
        crate::ast::Expr::StringLit { value } => value.clone(),
        crate::ast::Expr::Identifier { name, .. } | crate::ast::Expr::Symbol { name } => {
            name.clone()
        }
        crate::ast::Expr::QualifiedIdent { parts, .. } => parts.join("."),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> Program {
        crate::walk::parse(src).expect("parse")
    }

    #[test]
    fn known_pitch_recipe_passes() {
        let prog = parse("theory pitch : 12tet\n");
        check_theory_decls(&prog).expect("12tet should resolve");
    }

    #[test]
    fn section_merge_pitch_recipe_passes() {
        assert!(
            neume_genres::pitch_recipe("22edo").is_none(),
            "fixture must exercise the bundle-section merge rather than the genre fallback"
        );
        let prog = parse("theory pitch : 22edo\n");
        check_theory_decls(&prog).expect("22edo should resolve through neume-recipe");
    }

    #[test]
    fn known_tonal_progression_recipe_passes() {
        let prog = parse("theory tonal_progression : ii_v_i\n");
        check_theory_decls(&prog).expect("ii_v_i should resolve");
    }

    #[test]
    fn unknown_tonal_progression_recipe_errors() {
        let prog = parse("theory tonal_progression : completely_made_up\n");
        assert!(matches!(
            check_theory_decls(&prog),
            Err(ScheduleError::UnknownRecipe { axis, recipe, .. })
                if axis == "tonal_progression" && recipe == "completely_made_up"
        ));
    }

    #[test]
    fn unknown_pitch_recipe_errors() {
        let prog = parse("theory pitch : completely_made_up\n");
        let err = check_theory_decls(&prog).expect_err("should reject");
        match err {
            ScheduleError::UnknownRecipe { axis, recipe, .. } => {
                assert_eq!(axis, "pitch");
                assert_eq!(recipe, "completely_made_up");
            }
            other => panic!("expected UnknownRecipe, got {other:?}"),
        }
    }

    #[test]
    fn programless_theory_passes_check_model() {
        let prog = parse("voice kick on drums = \"bd ~ bd ~\"\n");
        check_program_theory(&prog, "test").expect("simple program");
    }
}
