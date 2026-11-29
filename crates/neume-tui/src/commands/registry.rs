//! Command name -> handler lookup.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::anyhow;
use neume_app::actions::{ActionArguments, ActionDefinition, ActionId};

use crate::app::App;
use crate::commands::{composition, genres, group, improv, midi, midi_clock, olog, plugin};

/// Context passed to every command handler.
pub struct CommandContext<'a> {
    /// Long-lived application state.
    pub app: &'a mut App,
}

/// Signature shared by every textual command.
pub type CommandFn =
    Arc<dyn Fn(&mut CommandContext<'_>, &[String]) -> Result<(), anyhow::Error> + Send + Sync>;

/// A registered command: name + handler.
#[derive(Clone)]
struct Entry {
    handler: CommandFn,
    action: Option<ActionId>,
}

/// In-memory command table.
#[derive(Clone, Default)]
pub struct CommandRegistry {
    entries: BTreeMap<String, Entry>,
}

impl CommandRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registry pre-populated with every command shipped in this crate.
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut r = Self::new();
        composition::install(&mut r);
        genres::install(&mut r);
        group::install(&mut r);
        improv::install(&mut r);
        midi::install(&mut r);
        midi_clock::install(&mut r);
        olog::install(&mut r);
        plugin::install(&mut r);
        r
    }

    /// Register `handler` under `name`. Any aliases also resolve to the
    /// same handler.
    pub fn register(&mut self, name: &'static str, aliases: &[&'static str], handler: CommandFn) {
        self.register_entry(
            name,
            aliases,
            Entry {
                handler,
                action: None,
            },
        );
    }

    /// Bind the native handler for an action to its catalog name and aliases.
    pub fn register_action(&mut self, action: ActionId, handler: CommandFn) {
        let definition = action.definition();
        self.register_entry(
            definition.command,
            definition.aliases,
            Entry {
                handler,
                action: Some(action),
            },
        );
    }

    fn register_entry(&mut self, name: &str, aliases: &[&str], entry: Entry) {
        for alias in aliases {
            self.entries.insert((*alias).to_owned(), entry.clone());
        }
        self.entries.insert(name.to_owned(), entry);
    }

    /// Dispatch a single command line.
    ///
    /// Most command arguments are tokenised with quote-aware
    /// whitespace handling. `eval` receives its source remainder
    /// verbatim so DSL quotes and spacing retain their meaning.
    pub fn dispatch(&self, line: &str, ctx: &mut CommandContext<'_>) -> Result<(), anyhow::Error> {
        let mut tokens = tokenize(line);
        if tokens.is_empty() {
            return Ok(());
        }
        let head = tokens.remove(0);
        let entry = self
            .entries
            .get(&head)
            .ok_or_else(|| anyhow!("unknown command `{head}`"))?;
        let preserves_source = entry.action.map_or(head == "eval", |id| {
            id.definition().arguments == ActionArguments::Expression
        });
        if preserves_source {
            // Evaluation consumes DSL source, so preserve quotes and
            // spacing instead of handing it shell-like path tokens.
            let source = line
                .trim_start()
                .strip_prefix(&head)
                .unwrap_or_default()
                .trim_start();
            let args = if source.is_empty() {
                Vec::new()
            } else {
                vec![source.to_owned()]
            };
            (entry.handler)(ctx, &args)
        } else {
            (entry.handler)(ctx, &tokens)
        }
    }

    /// True when `name` resolves to a registered command or alias.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// Catalog definition for a bound native command, including its aliases.
    #[must_use]
    pub fn registered_action(&self, name: &str) -> Option<&'static ActionDefinition> {
        self.entries.get(name)?.action.map(ActionId::definition)
    }

    /// Completion candidates for a partial line.
    #[must_use]
    pub fn completions(&self, prefix: &str) -> Vec<String> {
        let head = prefix.split_whitespace().next().unwrap_or("");
        let mut out: Vec<String> = self
            .entries
            .keys()
            .filter(|k| k.starts_with(head))
            .cloned()
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

fn tokenize(line: &str) -> Vec<String> {
    // Honour `"..."` and `'...'` quotes so paths with spaces parse.
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    for c in line.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
                out.push(std::mem::take(&mut buf));
            } else {
                buf.push(c);
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                if !buf.is_empty() {
                    out.push(std::mem::take(&mut buf));
                }
                quote = Some(c);
            }
            c if c.is_whitespace() => {
                if !buf.is_empty() {
                    out.push(std::mem::take(&mut buf));
                }
            }
            c => buf.push(c),
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_simple() {
        assert_eq!(tokenize("a b c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn tokenize_quoted_path() {
        assert_eq!(
            tokenize(r#"open "my piece.neu""#),
            vec!["open".to_owned(), "my piece.neu".to_owned()]
        );
    }

    #[test]
    fn dispatch_eval_preserves_dsl_quotes() {
        let registry = CommandRegistry::with_defaults();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        registry
            .dispatch("eval \"60 64\"", &mut ctx)
            .expect("evaluate mini notation");
        assert!(
            app.snapshot
                .last_message()
                .is_some_and(|message| message.text.contains("scheduled"))
        );
    }

    #[test]
    fn dispatch_unknown_errors() {
        let registry = CommandRegistry::with_defaults();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("xyz", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("unknown"));
    }

    #[test]
    fn completions_returns_matches() {
        let registry = CommandRegistry::with_defaults();
        let c = registry.completions("expo");
        assert!(c.contains(&"export".to_owned()));
    }

    #[test]
    fn catalog_names_and_aliases_resolve_to_the_same_handler_metadata() {
        let registry = CommandRegistry::with_defaults();
        let mut names = Vec::new();
        for definition in neume_app::actions::ACTION_CATALOG {
            for name in
                std::iter::once(definition.command).chain(definition.aliases.iter().copied())
            {
                assert_eq!(registry.registered_action(name), Some(definition));
                names.push(name.to_owned());
            }
        }
        names.sort();
        assert_eq!(registry.completions(""), names);
    }

    #[test]
    fn custom_registrations_keep_dispatch_and_completion() {
        let mut registry = CommandRegistry::with_defaults();
        registry.register(
            "custom",
            &["new"],
            Arc::new(|ctx, args| {
                ctx.app.snapshot.push_message(args.join(", "), false);
                Ok(())
            }),
        );
        assert_eq!(registry.registered_action("new"), None);
        assert_eq!(registry.completions("cust"), ["custom"]);
        let mut app = App::new();
        registry
            .dispatch(
                "new \"quoted text\" other",
                &mut CommandContext { app: &mut app },
            )
            .unwrap();
        assert_eq!(
            app.snapshot
                .last_message()
                .map(|message| message.text.as_str()),
            Some("quoted text, other"),
        );
    }
}
