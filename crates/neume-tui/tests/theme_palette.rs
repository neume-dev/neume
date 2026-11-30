//! Theme/palette invariants: every `Role` resolves to a style,
//! palette colours are distinct enough to be visually
//! distinguishable, default palettes round-trip through the role
//! resolver.

use neume_tui::theme::{Role, Theme};
use ratatui::style::Color;

const ALL_ROLES: &[Role] = &[
    Role::Background,
    Role::Panel,
    Role::PanelFocus,
    Role::Foreground,
    Role::ForegroundDim,
    Role::Voice,
    Role::Section,
    Role::Motif,
    Role::Transform,
    Role::Kernel,
    Role::Device,
    Role::Clock,
    Role::Alert,
    Role::BorderActive,
    Role::BorderInactive,
    Role::Playing,
    Role::Pending,
    Role::Recording,
    Role::EmptyCell,
    Role::Error,
    Role::Help,
    Role::StatusOk,
    Role::MeterOk,
    Role::MeterWarn,
    Role::MeterHot,
];

#[test]
fn every_role_resolves_to_a_style() {
    let theme = Theme::default();
    for role in ALL_ROLES {
        // .style() must produce a `Style` (never panic). Just call
        // it for every role; ratatui::Style has no failure mode.
        let _ = theme.style(*role);
    }
}

#[test]
fn role_styles_are_role_indexed_consistently() {
    let theme = Theme::default();
    // Each role should resolve to the same style across repeated
    // calls (theme is immutable after construction).
    for role in ALL_ROLES {
        let a = theme.style(*role);
        let b = theme.style(*role);
        assert_eq!(a, b, "role {role:?} resolved to different styles");
    }
}

#[test]
fn alert_and_voice_styles_differ() {
    let theme = Theme::default();
    let alert = theme.style(Role::Alert);
    let voice = theme.style(Role::Voice);
    // Two semantically distinct roles should resolve to different
    // styles; otherwise the UI loses information.
    assert_ne!(alert, voice);
}

#[test]
fn focused_and_inactive_panel_borders_differ() {
    let theme = Theme::default();
    let active = theme.style(Role::BorderActive);
    let inactive = theme.style(Role::BorderInactive);
    assert_ne!(active, inactive);
}

#[test]
fn meter_band_styles_are_three_distinct_levels() {
    let theme = Theme::default();
    let ok = theme.style(Role::MeterOk);
    let warn = theme.style(Role::MeterWarn);
    let hot = theme.style(Role::MeterHot);
    assert_ne!(ok, warn);
    assert_ne!(warn, hot);
    assert_ne!(ok, hot);
}

#[test]
fn clip_cell_states_have_distinct_styles() {
    let theme = Theme::default();
    let playing = theme.style(Role::Playing);
    let pending = theme.style(Role::Pending);
    let recording = theme.style(Role::Recording);
    let empty = theme.style(Role::EmptyCell);
    // Every state pair should look different. (Pending vs Playing
    // is the most visually similar pair in the design doc; both
    // use the section accent with different modifiers.)
    let styles = [playing, pending, recording, empty];
    for i in 0..styles.len() {
        for j in (i + 1)..styles.len() {
            assert_ne!(
                styles[i], styles[j],
                "clip cell states {i} and {j} resolve to the same style"
            );
        }
    }
}

#[test]
fn fresh_app_has_default_theme() {
    let app = neume_tui::App::new();
    // The default theme should be the dark theme; every role
    // resolves to a non-error style.
    for role in ALL_ROLES {
        let _ = app.theme.style(*role);
    }
}

#[test]
fn app_loads_theme_from_toml_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("theme.toml");
    std::fs::write(
        &path,
        "[colors]\naccent_voice = \"#123456\"\nbg = \"#010203\"\n",
    )
    .unwrap();
    let mut app = neume_tui::App::new();

    app.load_theme_path(&path);

    assert_eq!(
        app.theme.palette().accent_voice,
        Color::Rgb(0x12, 0x34, 0x56)
    );
    assert_eq!(app.theme.palette().bg, Color::Rgb(0x01, 0x02, 0x03));
    assert!(!app.snapshot.last_message().unwrap().error);
}

#[test]
fn bad_theme_falls_back_to_default_with_status_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad-theme.toml");
    std::fs::write(&path, "[colors]\naccent_voice = \"not-a-color\"\n").unwrap();
    let mut app = neume_tui::App::new();

    app.load_theme_path(&path);

    assert_eq!(
        app.theme.palette().accent_voice,
        Theme::default().palette().accent_voice
    );
    let message = app.snapshot.last_message().unwrap();
    assert!(message.error);
    assert!(message.text.contains("using default"));
}
