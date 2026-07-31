//! Shared validation for grammar-backed language views.

use panproto_schema::Schema;

use crate::registry::{Language, LanguageError};

/// Decide whether a recovered parse should surface as a syntax error.
///
/// Panproto's tree-sitter walker performs error recovery: rather than
/// returning an error from `parse`, it inserts an `ERROR`-kinded
/// vertex where the grammar could not match the source. A recovered
/// parse is therefore a successful `parse` whose Schema carries
/// `ERROR` vertices.
///
/// `recovered_content` records whether the view extracted a supported native
/// structure despite a surrounding recovery node. Malformed source that
/// yields no supported structure remains an error.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when `schema` contains an
/// `ERROR`-kinded vertex and `recovered_content` is `false`; `Ok(())`
/// otherwise.
pub(super) fn reject_error_nodes(
    schema: &Schema,
    language: Language,
    recovered_content: bool,
) -> Result<(), LanguageError> {
    if recovered_content {
        return Ok(());
    }
    let has_error = schema.vertices.values().any(|v| {
        let k: &str = v.kind.as_ref();
        k == "ERROR"
    });
    if has_error {
        Err(LanguageError::Parse(format!(
            "{language:?} source has a syntax error the grammar could not parse"
        )))
    } else {
        Ok(())
    }
}
