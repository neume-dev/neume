//! `:group` and `:groups` commands.

#[path = "e2e_harness.rs"]
mod harness;

use harness::E2eApp;

fn fresh() -> E2eApp {
    E2eApp::new(140, 40)
}

#[test]
fn groups_list_does_not_panic_when_empty() {
    let mut h = fresh();
    h.run_command("groups");
}

#[test]
fn group_without_subcommand_surfaces_usage_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_unknown_subcommand_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group elaborate");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_new_without_members_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group new mygrp");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_new_with_members_does_not_panic() {
    let mut h = fresh();
    // No live session, so this might surface an error or post a
    // message; either way: no panic.
    h.run_command("group new mygrp kick,snare");
}

#[test]
fn group_new_with_submix_flag_does_not_panic() {
    let mut h = fresh();
    h.run_command("group new mygrp kick,snare submix");
}

#[test]
fn group_vol_without_value_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group vol mygrp");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_mute_without_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group mute");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_solo_without_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group solo");
    assert!(h.app_mut().snapshot.messages.len() > before);
}

#[test]
fn group_rm_without_arg_surfaces_error() {
    let mut h = fresh();
    let before = h.app_mut().snapshot.messages.len();
    h.run_command("group rm");
    assert!(h.app_mut().snapshot.messages.len() > before);
}
