//! Genre-library commands: list, show, tree, compose, path.
//!
//! Wraps [`neume_genres::{list_genres, genre, compose_genres}`] and
//! drives the [`crate::widgets::genre_tree`] popup widget.

use std::sync::Arc;

use anyhow::{anyhow, bail};
use neume_genres::{Genre, compose_genres, genre, list_genres};

use neume_app::actions::ActionId;

use crate::commands::registry::{CommandContext, CommandRegistry};

/// Install the `:genres` and `:recipes` command set.
pub fn install(r: &mut CommandRegistry) {
    r.register_action(ActionId::Genres, Arc::new(genres));
    r.register_action(ActionId::Recipes, Arc::new(recipes));
}

fn genres(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let sub = args.first().map_or("list", String::as_str);
    let rest = &args.get(1..).unwrap_or(&[]);
    match sub {
        "list" => {
            list_subcmd(ctx, rest);
            Ok(())
        }
        "show" => show_subcmd(ctx, rest),
        "tree" => tree_subcmd(ctx, rest),
        "compose" => compose_subcmd(ctx, rest),
        "path" => path_subcmd(ctx, rest),
        "punctuations" => activation_subcmd(
            ctx,
            rest,
            "punctuation",
            &neume_genres::punctuation_names(),
            neume_genres::punctuation_view,
        ),
        "role-schemes" => activation_subcmd(
            ctx,
            rest,
            "role scheme",
            &neume_genres::role_scheme_names(),
            neume_genres::role_scheme_view,
        ),
        other => {
            bail!(
                "unknown :genres subcommand `{other}` (try list / show / tree / compose / path / punctuations / role-schemes)"
            )
        }
    }
}

fn recipes(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    // `:recipes [-a AXIS] [NAME]`. With no NAME, list every recipe on
    // the given axis (default `pitch`). With NAME, surface that single
    // recipe's JSON.
    let mut axis = "pitch".to_owned();
    let mut name: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-a"
            && let Some(next) = args.get(i + 1)
        {
            axis.clone_from(next);
            i += 2;
            continue;
        }
        name = Some(args[i].clone());
        i += 1;
    }
    let names_on_axis = recipe_names(&axis)?;
    if let Some(want) = name {
        if !names_on_axis.iter().any(|n| n == &want) {
            bail!("no recipe `{want}` on axis `{axis}`");
        }
        let json = recipe_json(&axis, &want)?;
        ctx.app.snapshot.popup = Some(format!("recipe {axis}::{want}\n\n{json}"));
        ctx.app
            .snapshot
            .push_message(format!("recipe {axis}::{want}: see popup"), false);
    } else {
        let summary = format!(
            "axis `{axis}` has {} recipes: {}",
            names_on_axis.len(),
            names_on_axis.join(", ")
        );
        ctx.app.snapshot.push_message(summary, false);
    }
    Ok(())
}

fn list_subcmd(ctx: &mut CommandContext<'_>, args: &[String]) {
    let filter = args.first().map(String::as_str);
    let all = list_genres();
    let matching: Vec<&'static str> = match filter {
        None => all,
        Some(needle) => {
            // Two filter modes: if `needle` is itself a registered
            // genre name, return every genre in its descendant set.
            // Otherwise treat it as a substring filter.
            if genre(needle).is_some() {
                let mut out = Vec::new();
                for name in all {
                    if descends_from(name, needle) {
                        out.push(name);
                    }
                }
                out
            } else {
                all.into_iter().filter(|n| n.contains(needle)).collect()
            }
        }
    };
    let body = matching.join("\n");
    let title = match filter {
        None => format!("{} genres registered", matching.len()),
        Some(n) => format!("{} genres match `{n}`", matching.len()),
    };
    ctx.app.snapshot.popup = Some(format!("{title}\n\n{body}"));
    ctx.app.snapshot.push_message(title, false);
}

fn show_subcmd(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :genres show NAME"))?;
    let g = genre(name).ok_or_else(|| anyhow!("unknown genre `{name}`"))?;
    let json = serde_json::to_string_pretty(g).map_err(|e| anyhow!("serde: {e}"))?;
    ctx.app.snapshot.popup = Some(format!("genre {name}\n\n{json}"));
    ctx.app
        .snapshot
        .push_message(format!("genre {name}: see popup"), false);
    Ok(())
}

fn tree_subcmd(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :genres tree NAME"))?;
    let g = genre(name).ok_or_else(|| anyhow!("unknown genre `{name}`"))?;
    let mut out = String::new();
    render_tree(g, 0, &mut out);
    ctx.app.snapshot.popup = Some(format!("inheritance tree: {name}\n\n{out}"));
    ctx.app
        .snapshot
        .push_message(format!("tree {name}: see popup"), false);
    Ok(())
}

fn compose_subcmd(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :genres compose NAME1 NAME2 [NAME...]");
    }
    let names: Vec<&str> = args.iter().map(String::as_str).collect();
    let composed = compose_genres(&names, None, None).map_err(|e| anyhow!("compose: {e}"))?;
    let json = serde_json::to_string_pretty(&composed).map_err(|e| anyhow!("serde: {e}"))?;
    let title = format!("compose {}", names.join(" + "));
    ctx.app.snapshot.popup = Some(format!("{title}\n\n{json}"));
    ctx.app.snapshot.push_message(title, false);
    Ok(())
}

fn path_subcmd(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :genres path NAME1 NAME2");
    }
    let a = &args[0];
    let b = &args[1];
    let left = ancestors_inclusive(a)?;
    let right = ancestors_inclusive(b)?;
    let shared: Vec<&String> = left.iter().filter(|n| right.contains(n)).collect();
    let body = if shared.is_empty() {
        "(no shared lineage; both genres only inherit from the implicit root)".to_owned()
    } else {
        shared
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let title = format!("shared lineage: {a} <-> {b} ({} ancestors)", shared.len());
    ctx.app.snapshot.popup = Some(format!("{title}\n\n{body}"));
    ctx.app.snapshot.push_message(title, false);
    Ok(())
}

fn activation_subcmd(
    ctx: &mut CommandContext<'_>,
    args: &[String],
    kind: &str,
    names: &[&'static str],
    lookup: impl Fn(&str) -> Option<serde_json::Value>,
) -> Result<(), anyhow::Error> {
    match args.first().map_or("list", String::as_str) {
        "list" => {
            let title = format!("{} {kind}s registered", names.len());
            ctx.app.snapshot.popup = Some(format!("{title}\n\n{}", names.join("\n")));
            ctx.app.snapshot.push_message(title, false);
            Ok(())
        }
        "show" => {
            let name = args
                .get(1)
                .ok_or_else(|| anyhow!("usage: :genres {kind}s show NAME"))?;
            let value = lookup(name).ok_or_else(|| anyhow!("unknown {kind} `{name}`"))?;
            let body =
                serde_json::to_string_pretty(&value).map_err(|error| anyhow!("serde: {error}"))?;
            ctx.app.snapshot.popup = Some(format!("{kind} {name}\n\n{body}"));
            ctx.app
                .snapshot
                .push_message(format!("{kind} {name}: see popup"), false);
            Ok(())
        }
        action => bail!("unknown {kind} action `{action}` (try list / show)"),
    }
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn descends_from(child: &str, ancestor: &str) -> bool {
    if child == ancestor {
        return true;
    }
    let Some(g) = genre(child) else { return false };
    g.refines.iter().any(|p| descends_from(p, ancestor))
}

fn ancestors_inclusive(name: &str) -> Result<Vec<String>, anyhow::Error> {
    let mut out = Vec::new();
    visit(name, &mut out)?;
    Ok(out)
}

fn visit(name: &str, out: &mut Vec<String>) -> Result<(), anyhow::Error> {
    let g = genre(name).ok_or_else(|| anyhow!("unknown genre `{name}`"))?;
    if !out.iter().any(|n| n == name) {
        out.push(name.to_owned());
    }
    for parent in &g.refines {
        visit(parent, out)?;
    }
    Ok(())
}

fn render_tree(g: &Genre, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    out.push_str(&format!("{indent}- {}\n", g.name));
    for parent in &g.refines {
        if let Some(p) = genre(parent) {
            render_tree(p, depth + 1, out);
        } else {
            out.push_str(&format!("{indent}  - {parent} (missing)\n"));
        }
    }
}

fn recipe_names(axis: &str) -> Result<Vec<String>, anyhow::Error> {
    let mut v: Vec<String> = match axis {
        "pitch" => neume_genres::PITCH_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "rhythm" => neume_genres::RHYTHM_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "form" => neume_genres::FORM_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "motif" => neume_genres::MOTIF_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "interaction" => neume_genres::INTERACTION_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "timbre" => neume_genres::TIMBRE_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "space" => neume_genres::SPACE_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "control" => neume_genres::CONTROL_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "groove" => neume_genres::GROOVE_RECIPES
            .keys()
            .map(|s| (*s).to_owned())
            .collect(),
        "series" => neume_recipe::SERIES_OPERATIONS
            .iter()
            .map(|operation| operation.name.to_owned())
            .collect(),
        other => bail!(
            "unknown axis `{other}` (pitch | rhythm | form | motif | interaction | timbre | space | control | groove | series)"
        ),
    };
    v.sort();
    Ok(v)
}

fn recipe_json(axis: &str, name: &str) -> Result<String, anyhow::Error> {
    let v = match axis {
        "pitch" => serde_json::to_value(neume_genres::pitch_recipe(name)),
        "rhythm" => serde_json::to_value(neume_genres::rhythm_recipe(name)),
        "form" => serde_json::to_value(neume_genres::form_recipe(name)),
        "motif" => serde_json::to_value(neume_genres::motif_recipe(name)),
        "interaction" => serde_json::to_value(neume_genres::interaction_recipe(name)),
        "timbre" => serde_json::to_value(neume_genres::timbre_recipe(name)),
        "space" => serde_json::to_value(neume_genres::space_recipe(name)),
        "control" => serde_json::to_value(neume_genres::control_recipe(name)),
        "groove" => serde_json::to_value(neume_genres::groove_recipe(name)),
        "series" => serde_json::to_value(neume_recipe::series_operation(name)),
        other => bail!("unknown axis `{other}`"),
    }
    .map_err(|e| anyhow!("serde: {e}"))?;
    serde_json::to_string_pretty(&v).map_err(|e| anyhow!("serde: {e}"))
}

#[cfg(test)]
mod tests {
    use crate::app::App;

    fn run(line: &str) -> App {
        let mut app = App::new();
        app.run_command_line(line);
        app
    }

    #[test]
    fn genres_list_populates_popup() {
        let app = run("genres list");
        assert!(app.snapshot.popup.is_some());
        let body = app.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("western_12tet"));
    }

    #[test]
    fn genres_list_filters_by_parent() {
        let app = run("genres list ambient");
        let body = app.snapshot.popup.as_ref().unwrap();
        // ambient_techno descends from ambient, so the filter must pick it up.
        assert!(body.contains("ambient_techno"));
    }

    #[test]
    fn genres_show_emits_json_in_popup() {
        let app = run("genres show western_12tet");
        let body = app.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("\"name\": \"western_12tet\""));
    }

    #[test]
    fn genres_tree_lists_inheritance_chain() {
        let app = run("genres tree dub_techno");
        let body = app.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("dub_techno"));
        assert!(body.contains("dub"));
        assert!(body.contains("minimal_techno"));
    }

    #[test]
    fn genres_compose_emits_pushout_json() {
        let app = run("genres compose ambient techno");
        let body = app.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("ambient + techno"));
    }

    #[test]
    fn genres_path_finds_shared_ancestors() {
        let app = run("genres path dub_techno ambient_techno");
        let body = app.snapshot.popup.as_ref().unwrap();
        // both inherit from techno transitively.
        assert!(body.contains("techno"));
    }

    #[test]
    fn punctuation_commands_use_their_own_namespace() {
        let listed = run("genres punctuations list");
        assert!(
            listed
                .snapshot
                .popup
                .as_ref()
                .unwrap()
                .contains("theka_teental")
        );

        let shown = run("genres punctuations show theka_teental");
        let body = shown.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("\"namespace\": \"punctuation\""));
        assert!(body.contains("\"stroke\": \"tin\""));
    }

    #[test]
    fn role_scheme_commands_use_their_own_namespace() {
        let listed = run("genres role-schemes list");
        assert!(
            listed
                .snapshot
                .popup
                .as_ref()
                .unwrap()
                .contains("kotekan_polos_sangsih")
        );

        let shown = run("genres role-schemes show kotekan_polos_sangsih");
        let body = shown.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("\"namespace\": \"role_scheme\""));
        assert!(body.contains("\"arity\": 2"));
        assert!(body.contains("\"name\": \"sangsih\""));
    }

    #[test]
    fn recipes_axis_pitch_lists_12tet() {
        let mut app = App::new();
        app.run_command_line("recipes -a pitch");
        let msg = app.snapshot.last_message().unwrap();
        assert!(msg.text.contains("12tet"));
    }

    #[test]
    fn recipes_axis_pitch_show_one() {
        let app = run("recipes -a pitch 12tet");
        let body = app.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("12tet"));
    }

    #[test]
    fn recipes_axis_series_lists_and_describes_operations() {
        let listed = run("recipes -a series");
        assert!(listed.snapshot.last_message().unwrap().text.contains("ri"));
        let shown = run("recipes -a series m");
        let body = shown.snapshot.popup.as_ref().unwrap();
        assert!(body.contains("\"argument\": \"unit\""));
    }
}
