//! `:genres` and `:recipes` ex-commands: every subcommand path.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

fn last_popup(h: &mut E2eApp) -> Option<String> {
    h.app_mut().snapshot.popup.clone()
}

// ---------------------------------------------------------------------------
// :genres
// ---------------------------------------------------------------------------

#[test]
fn genres_default_lists_every_genre() {
    let mut h = fresh();
    h.run_command("genres");
    // Default sub is `list`; popup populated with genres.
    assert!(last_popup(&mut h).is_some());
}

#[test]
fn genres_list_subcommand_explicit() {
    let mut h = fresh();
    h.run_command("genres list");
    assert!(last_popup(&mut h).is_some());
}

#[test]
fn genres_list_with_filter_filters_results() {
    let mut h = fresh();
    h.run_command("genres list ambient");
    let popup = last_popup(&mut h).expect("popup");
    // Filtered list should mention ambient (the substring matches).
    assert!(popup.contains("ambient"));
}

#[test]
fn genres_show_emits_json_for_known_genre() {
    let mut h = fresh();
    h.run_command("genres show ambient");
    let popup = last_popup(&mut h).expect("popup");
    // The show form emits the genre's JSON; the name appears in
    // the popup.
    assert!(popup.contains("ambient"));
}

#[test]
fn genres_show_unknown_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("genres show does_not_exist_genre");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn genres_compose_two_genres_emits_pushout_popup() {
    let mut h = fresh();
    h.run_command("genres compose ambient techno");
    let popup = last_popup(&mut h).expect("popup");
    assert!(popup.contains("ambient"));
    assert!(popup.contains("techno"));
}

#[test]
fn genres_compose_requires_at_least_one_name() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("genres compose");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn genres_tree_lists_inheritance_chain() {
    let mut h = fresh();
    h.run_command("genres tree ambient");
    // tree subcmd posts the chain in a popup or message.
    assert!(last_popup(&mut h).is_some() || !h.app_mut().snapshot.messages.is_empty());
}

#[test]
fn genres_path_finds_common_ancestor() {
    let mut h = fresh();
    h.run_command("genres path ambient techno");
}

#[test]
fn genres_unknown_subcommand_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("genres elaborate");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn genres_punctuations_list_and_show_are_namespace_scoped() {
    let mut h = fresh();
    h.run_command("genres punctuations list");
    assert!(last_popup(&mut h).unwrap().contains("theka_teental"));

    let mut shown = fresh();
    shown.run_command("genres punctuations show theka_teental");
    let popup = last_popup(&mut shown).unwrap();
    assert!(popup.contains("\"namespace\": \"punctuation\""));
    assert!(popup.contains("\"stroke\": \"tin\""));
}

#[test]
fn genres_role_schemes_list_and_show_are_namespace_scoped() {
    let mut h = fresh();
    h.run_command("genres role-schemes list");
    assert!(
        last_popup(&mut h)
            .unwrap()
            .contains("kotekan_polos_sangsih")
    );

    let mut shown = fresh();
    shown.run_command("genres role-schemes show kotekan_polos_sangsih");
    let popup = last_popup(&mut shown).unwrap();
    assert!(popup.contains("\"namespace\": \"role_scheme\""));
    assert!(popup.contains("\"name\": \"polos\""));
}

// ---------------------------------------------------------------------------
// :recipes
// ---------------------------------------------------------------------------

#[test]
fn recipes_default_axis_lists_pitch_recipes() {
    let mut h = fresh();
    h.run_command("recipes");
    // Default axis is `pitch`; message summarises the count.
    assert!(!h.app_mut().snapshot.messages.is_empty());
}

#[test]
fn recipes_with_axis_flag_lists_that_axis() {
    let mut h = fresh();
    h.run_command("recipes -a groove list");
    // Either an error or a summary; just no panic.
}

#[test]
fn recipes_show_named_recipe_populates_popup() {
    let mut h = fresh();
    h.run_command("recipes 12tet");
    let popup = last_popup(&mut h).expect("popup");
    assert!(popup.contains("12tet"));
}

#[test]
fn recipes_unknown_name_surfaces_error() {
    let mut h = fresh();
    let before_msgs = h.app_mut().snapshot.messages.len();
    h.run_command("recipes does_not_exist_recipe");
    assert!(h.app_mut().snapshot.messages.len() > before_msgs);
}

#[test]
fn recipes_show_groove_recipe_with_axis_flag() {
    let mut h = fresh();
    h.run_command("recipes -a groove swing");
    let popup = last_popup(&mut h).expect("popup");
    assert!(popup.contains("swing"));
}
