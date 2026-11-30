//! Palette and role-mapping for the TUI.
//!
//! Every widget looks up its colours by *role name* rather than by
//! literal `Color::Rgb(...)`. A role is one of the structural
//! categories of meaning the design document fixes (voice, section,
//! motif, transform, kernel, device, clock, alert, plus base background /
//! foreground tones). The active [`Theme`] owns one [`ratatui::style::Style`]
//! per role; widgets call [`Theme::style`] to fetch it.
//!
//! A theme can be loaded from a TOML file (see [`Theme::from_toml_str`])
//! that follows the format described in the design document; the
//! default theme is the dark palette listed there.

use std::collections::HashMap;
use std::path::Path;

use ratatui::style::{Color, Modifier, Style};
use serde::Deserialize;

/// A role is a stable name for a *kind* of element in the UI.
///
/// Roles are deliberately structural (`Voice`, `Section`, `Motif`,
/// `Transform`, `Kernel`, `Device`, `Clock`, `Alert`) plus the
/// container-level slots (`Background`, `Panel`, `PanelFocus`,
/// `Foreground`, `ForegroundDim`, `BorderActive`, `BorderInactive`).
/// Composite states (`Playing`, `Pending`, `Recording`, `Empty`,
/// `Error`, `Help`, `StatusOk`, `MeterOk`, `MeterWarn`, `MeterHot`)
/// resolve to a foreground / background pair derived from the accent
/// palette, so theme files can override only the base palette and
/// inherit consistent state styling.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Application background.
    Background,
    /// Inactive panel background.
    Panel,
    /// Focused panel background.
    PanelFocus,
    /// Default foreground.
    Foreground,
    /// Secondary foreground (separators, dim text).
    ForegroundDim,
    /// Voice / track identifier accent.
    Voice,
    /// Section / scene accent.
    Section,
    /// Pattern / motif / mini-notation accent.
    Motif,
    /// Transform / automation accent.
    Transform,
    /// Improv kernel / handler accent.
    Kernel,
    /// Bus / device / port accent.
    Device,
    /// Transport / tempo / meter / bars.beats accent.
    Clock,
    /// Error / alert accent.
    Alert,
    /// Active panel border style.
    BorderActive,
    /// Inactive panel border style.
    BorderInactive,
    /// Currently-playing clip cell style.
    Playing,
    /// Pending-launch clip cell style.
    Pending,
    /// Recording clip cell style.
    Recording,
    /// Empty clip cell style.
    EmptyCell,
    /// Error status line style.
    Error,
    /// Help overlay body style.
    Help,
    /// Healthy status line style.
    StatusOk,
    /// Peak meter low-band style.
    MeterOk,
    /// Peak meter mid-band style.
    MeterWarn,
    /// Peak meter hot-band style.
    MeterHot,
}

/// The eight palette swatches plus the soft companions, indexed by
/// role.
#[derive(Clone, Debug)]
pub struct Palette {
    /// Application background.
    pub bg: Color,
    /// Inactive panel background.
    pub bg_panel: Color,
    /// Focused panel background.
    pub bg_panel_focus: Color,
    /// Default foreground.
    pub fg: Color,
    /// Secondary foreground (separators, dim text).
    pub fg_dim: Color,
    /// Voice / track accent.
    pub accent_voice: Color,
    /// Section / scene accent.
    pub accent_section: Color,
    /// Motif / mini-notation accent.
    pub accent_motif: Color,
    /// Transform accent.
    pub accent_transform: Color,
    /// Kernel accent.
    pub accent_kernel: Color,
    /// Device accent.
    pub accent_device: Color,
    /// Transport / clock accent.
    pub accent_clock: Color,
    /// Alert accent.
    pub accent_alert: Color,
    /// Soft companion for `accent_section` (used as a background).
    pub accent_section_soft: Color,
    /// Soft companion for `accent_alert` (used as a background).
    pub accent_alert_soft: Color,
}

impl Palette {
    /// The default dark palette specified by the design document.
    ///
    /// Built on ANSI 256-colour indexed entries rather than 24-bit
    /// RGB so the palette renders correctly on every modern terminal
    /// (Terminal.app, iTerm2, kitty, Alacritty, ghostty, ...).
    /// Several common macOS terminals silently drop true-colour SGR
    /// sequences while honouring 256-colour indexed sequences, so
    /// indexed is the right default. Themes that want true-colour
    /// can override via TOML.
    #[must_use]
    pub fn default_dark() -> Self {
        Self {
            bg: Color::Indexed(234), // near-black
            bg_panel: Color::Indexed(235),
            bg_panel_focus: Color::Indexed(236),
            fg: Color::Indexed(252),               // light grey
            fg_dim: Color::Indexed(244),           // medium grey
            accent_voice: Color::Indexed(111),     // soft blue
            accent_section: Color::Indexed(150),   // soft green
            accent_motif: Color::Indexed(211),     // pink
            accent_transform: Color::Indexed(215), // orange
            accent_kernel: Color::Indexed(141),    // lavender
            accent_device: Color::Indexed(117),    // cyan
            accent_clock: Color::Indexed(222),     // yellow
            accent_alert: Color::Indexed(203),     // red
            accent_section_soft: Color::Indexed(22),
            accent_alert_soft: Color::Indexed(52),
        }
    }
}

/// A fully-resolved theme: every [`Role`] points to a concrete
/// [`Style`].
#[derive(Clone, Debug)]
pub struct Theme {
    palette: Palette,
    styles: HashMap<Role, Style>,
}

impl Default for Theme {
    fn default() -> Self {
        Self::from_palette(Palette::default_dark())
    }
}

impl Theme {
    /// Build a theme from a palette by mapping every role to a
    /// derived style.
    #[must_use]
    pub fn from_palette(palette: Palette) -> Self {
        let mut styles: HashMap<Role, Style> = HashMap::new();
        styles.insert(
            Role::Background,
            Style::default().bg(palette.bg).fg(palette.fg),
        );
        styles.insert(
            Role::Panel,
            Style::default().bg(palette.bg_panel).fg(palette.fg),
        );
        styles.insert(
            Role::PanelFocus,
            Style::default().bg(palette.bg_panel_focus).fg(palette.fg),
        );
        styles.insert(Role::Foreground, Style::default().fg(palette.fg));
        styles.insert(Role::ForegroundDim, Style::default().fg(palette.fg_dim));
        styles.insert(Role::Voice, Style::default().fg(palette.accent_voice));
        styles.insert(Role::Section, Style::default().fg(palette.accent_section));
        styles.insert(Role::Motif, Style::default().fg(palette.accent_motif));
        styles.insert(
            Role::Transform,
            Style::default().fg(palette.accent_transform),
        );
        styles.insert(Role::Kernel, Style::default().fg(palette.accent_kernel));
        styles.insert(Role::Device, Style::default().fg(palette.accent_device));
        styles.insert(Role::Clock, Style::default().fg(palette.accent_clock));
        styles.insert(Role::Alert, Style::default().fg(palette.accent_alert));
        styles.insert(
            Role::BorderActive,
            Style::default()
                .fg(palette.accent_voice)
                .add_modifier(Modifier::BOLD),
        );
        styles.insert(Role::BorderInactive, Style::default().fg(palette.fg_dim));
        styles.insert(
            Role::Playing,
            Style::default()
                .fg(palette.accent_section)
                .bg(palette.accent_section_soft),
        );
        styles.insert(
            Role::Pending,
            Style::default()
                .fg(palette.accent_section)
                .bg(palette.bg_panel_focus),
        );
        styles.insert(
            Role::Recording,
            Style::default()
                .fg(palette.accent_alert)
                .bg(palette.accent_alert_soft),
        );
        styles.insert(
            Role::EmptyCell,
            Style::default().fg(palette.fg_dim).bg(palette.bg_panel),
        );
        styles.insert(Role::Error, Style::default().fg(palette.accent_alert));
        styles.insert(
            Role::Help,
            Style::default().fg(palette.fg).bg(palette.bg_panel_focus),
        );
        styles.insert(Role::StatusOk, Style::default().fg(palette.fg_dim));
        styles.insert(Role::MeterOk, Style::default().fg(palette.accent_section));
        styles.insert(Role::MeterWarn, Style::default().fg(palette.accent_clock));
        styles.insert(Role::MeterHot, Style::default().fg(palette.accent_alert));
        Self { palette, styles }
    }

    /// Look up the style bound to a role. Roles are exhaustive so
    /// every variant resolves to a real style.
    #[must_use]
    pub fn style(&self, role: Role) -> Style {
        self.styles.get(&role).copied().unwrap_or_default()
    }

    /// Active palette.
    #[must_use]
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    /// Parse a theme from a TOML string. Unknown keys are accepted as
    /// no-ops so a config file can carry forward-compatible fields.
    pub fn from_toml_str(src: &str) -> Result<Self, ThemeError> {
        let parsed: ThemeFile = toml::from_str(src).map_err(ThemeError::Parse)?;
        let mut palette = Palette::default_dark();
        if let Some(colors) = parsed.colors {
            apply_color(&mut palette.bg, colors.bg.as_deref())?;
            apply_color(&mut palette.bg_panel, colors.bg_panel.as_deref())?;
            apply_color(
                &mut palette.bg_panel_focus,
                colors.bg_panel_focus.as_deref(),
            )?;
            apply_color(&mut palette.fg, colors.fg.as_deref())?;
            apply_color(&mut palette.fg_dim, colors.fg_dim.as_deref())?;
            apply_color(&mut palette.accent_voice, colors.accent_voice.as_deref())?;
            apply_color(
                &mut palette.accent_section,
                colors.accent_section.as_deref(),
            )?;
            apply_color(&mut palette.accent_motif, colors.accent_motif.as_deref())?;
            apply_color(
                &mut palette.accent_transform,
                colors.accent_transform.as_deref(),
            )?;
            apply_color(&mut palette.accent_kernel, colors.accent_kernel.as_deref())?;
            apply_color(&mut palette.accent_device, colors.accent_device.as_deref())?;
            apply_color(&mut palette.accent_clock, colors.accent_clock.as_deref())?;
            apply_color(&mut palette.accent_alert, colors.accent_alert.as_deref())?;
        }
        Ok(Self::from_palette(palette))
    }

    /// Load a theme from a TOML file on disk.
    pub fn from_toml_file(path: &Path) -> Result<Self, ThemeError> {
        let src = std::fs::read_to_string(path).map_err(ThemeError::Io)?;
        Self::from_toml_str(&src)
    }
}

fn apply_color(target: &mut Color, raw: Option<&str>) -> Result<(), ThemeError> {
    let Some(value) = raw else { return Ok(()) };
    *target = parse_hex(value)?;
    Ok(())
}

fn parse_hex(s: &str) -> Result<Color, ThemeError> {
    let trimmed = s.trim().trim_start_matches('#');
    if trimmed.len() != 6 {
        return Err(ThemeError::BadColor {
            token: s.to_owned(),
        });
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).map_err(|_| ThemeError::BadColor {
        token: s.to_owned(),
    })?;
    let g = u8::from_str_radix(&trimmed[2..4], 16).map_err(|_| ThemeError::BadColor {
        token: s.to_owned(),
    })?;
    let b = u8::from_str_radix(&trimmed[4..6], 16).map_err(|_| ThemeError::BadColor {
        token: s.to_owned(),
    })?;
    Ok(Color::Rgb(r, g, b))
}

#[derive(Debug, Deserialize)]
struct ThemeFile {
    colors: Option<ColorsTable>,
}

#[derive(Debug, Deserialize)]
struct ColorsTable {
    bg: Option<String>,
    bg_panel: Option<String>,
    bg_panel_focus: Option<String>,
    fg: Option<String>,
    fg_dim: Option<String>,
    accent_voice: Option<String>,
    accent_section: Option<String>,
    accent_motif: Option<String>,
    accent_transform: Option<String>,
    accent_kernel: Option<String>,
    accent_device: Option<String>,
    accent_clock: Option<String>,
    accent_alert: Option<String>,
}

/// Failure modes when loading a theme file.
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    /// I/O failure reading a theme file.
    #[error("could not read theme file: {0}")]
    Io(#[source] std::io::Error),
    /// TOML parse failure.
    #[error("theme TOML parse error: {0}")]
    Parse(#[source] toml::de::Error),
    /// A `#rrggbb` color literal was malformed.
    #[error("invalid colour token `{token}`; expected `#rrggbb`")]
    BadColor {
        /// The offending colour string.
        token: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_resolves_all_roles() {
        let theme = Theme::default();
        for role in [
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
        ] {
            let s = theme.style(role);
            assert!(
                s.fg.is_some() || s.bg.is_some(),
                "role {role:?} has empty style"
            );
        }
    }

    #[test]
    fn theme_loads_from_toml() {
        let src = "[colors]\nbg = \"#000000\"\naccent_voice = \"#112233\"\n";
        let theme = Theme::from_toml_str(src).unwrap();
        assert_eq!(theme.palette().bg, Color::Rgb(0, 0, 0));
        assert_eq!(theme.palette().accent_voice, Color::Rgb(0x11, 0x22, 0x33));
        // Unrelated palette entries retain their defaults.
        assert_eq!(
            theme.palette().accent_section,
            Palette::default_dark().accent_section
        );
    }

    #[test]
    fn bad_hex_rejected() {
        let err = Theme::from_toml_str("[colors]\nbg = \"not-a-color\"\n").unwrap_err();
        assert!(matches!(err, ThemeError::BadColor { .. }));
    }
}
