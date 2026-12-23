// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The app's look: one palette for dark mode and one for light mode, softer
//! than egui's defaults, with rounder corners, more room and larger text.
//!
//! The app follows the system's choice of dark or light. Status colors are
//! picked per palette so they stay readable on both, and they are never the
//! only clue: every status also has an icon and a text.

use eframe::egui::{
    self, epaint::Shadow, style::Selection, Color32, CornerRadius, FontFamily, FontId, Margin,
    Stroke, Style, TextStyle, Theme, Visuals,
};

/// What a status means for the user, independent of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Reachable or available.
    Good,
    /// Lost or out of reach.
    Bad,
    /// Not known: documentation is missing.
    Warning,
}

/// The color of `tone` on the current palette.
#[must_use]
pub fn tone(visuals: &Visuals, tone: Tone) -> Color32 {
    match (visuals.dark_mode, tone) {
        (true, Tone::Good) => Color32::from_rgb(0x3f, 0xb9, 0x50),
        (true, Tone::Bad) => Color32::from_rgb(0xf8, 0x51, 0x49),
        (true, Tone::Warning) => Color32::from_rgb(0xd2, 0x99, 0x22),
        (false, Tone::Good) => Color32::from_rgb(0x1a, 0x7f, 0x37),
        (false, Tone::Bad) => Color32::from_rgb(0xcf, 0x22, 0x2e),
        (false, Tone::Warning) => Color32::from_rgb(0x9a, 0x67, 0x00),
    }
}

/// The background behind the graph, a little apart from the panels.
#[must_use]
pub fn canvas(visuals: &Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_rgb(0x11, 0x13, 0x18)
    } else {
        Color32::from_rgb(0xec, 0xee, 0xf2)
    }
}

/// The color of highlights: focus, selection, the edges of a hovered node.
#[must_use]
pub fn accent(visuals: &Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_rgb(0x6e, 0xa8, 0xfe)
    } else {
        Color32::from_rgb(0x1f, 0x6f, 0xeb)
    }
}

/// Installs both palettes; egui picks the one matching the system.
pub fn install(context: &egui::Context) {
    context.set_style_of(Theme::Dark, style(Theme::Dark));
    context.set_style_of(Theme::Light, style(Theme::Light));
}

fn style(theme: Theme) -> Style {
    let mut style = Style {
        visuals: visuals(theme),
        ..Style::default()
    };
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(8.0, 6.0);
    spacing.button_padding = egui::vec2(10.0, 4.0);
    spacing.interact_size.y = 24.0;
    spacing.window_margin = Margin::same(12);
    spacing.menu_margin = Margin::same(6);
    style
}

/// Shades of one palette, from the darkest background to the strongest text.
struct Palette {
    dark: bool,
    window: Color32,
    panel: Color32,
    field: Color32,
    faint: Color32,
    button: Color32,
    hovered: Color32,
    pressed: Color32,
    line: Color32,
    text: Color32,
    strong: Color32,
    shadow: u8,
}

const DARK: Palette = Palette {
    dark: true,
    window: Color32::from_rgb(0x1d, 0x21, 0x29),
    panel: Color32::from_rgb(0x17, 0x1a, 0x21),
    field: Color32::from_rgb(0x10, 0x12, 0x17),
    faint: Color32::from_rgb(0x1c, 0x20, 0x28),
    button: Color32::from_rgb(0x26, 0x2b, 0x35),
    hovered: Color32::from_rgb(0x30, 0x37, 0x45),
    pressed: Color32::from_rgb(0x3a, 0x42, 0x52),
    line: Color32::from_rgb(0x2c, 0x32, 0x3d),
    text: Color32::from_rgb(0xb4, 0xba, 0xc6),
    strong: Color32::from_rgb(0xec, 0xef, 0xf4),
    shadow: 90,
};

const LIGHT: Palette = Palette {
    dark: false,
    window: Color32::WHITE,
    panel: Color32::from_rgb(0xf6, 0xf7, 0xf9),
    field: Color32::WHITE,
    faint: Color32::from_rgb(0xee, 0xf0, 0xf4),
    button: Color32::from_rgb(0xe6, 0xe9, 0xee),
    hovered: Color32::from_rgb(0xdb, 0xdf, 0xe6),
    pressed: Color32::from_rgb(0xcc, 0xd2, 0xdb),
    line: Color32::from_rgb(0xd5, 0xd9, 0xe0),
    text: Color32::from_rgb(0x3a, 0x40, 0x4b),
    strong: Color32::from_rgb(0x10, 0x13, 0x18),
    shadow: 28,
};

fn visuals(theme: Theme) -> Visuals {
    let (mut visuals, palette) = match theme {
        Theme::Dark => (Visuals::dark(), DARK),
        Theme::Light => (Visuals::light(), LIGHT),
    };
    let accent = accent(&visuals);
    let round = CornerRadius::same(6);

    visuals.panel_fill = palette.panel;
    visuals.window_fill = palette.window;
    visuals.extreme_bg_color = palette.field;
    visuals.faint_bg_color = palette.faint;
    visuals.window_stroke = Stroke::new(1.0, palette.line);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(palette.shadow),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(palette.shadow),
    };
    visuals.hyperlink_color = accent;
    visuals.selection = Selection {
        bg_fill: accent.gamma_multiply(if palette.dark { 0.35 } else { 0.25 }),
        stroke: Stroke::new(1.0, if palette.dark { palette.strong } else { accent }),
    };

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.panel;
    widgets.noninteractive.weak_bg_fill = palette.panel;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.line);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    for (state, fill) in [
        (&mut widgets.inactive, palette.button),
        (&mut widgets.hovered, palette.hovered),
        (&mut widgets.active, palette.pressed),
        (&mut widgets.open, palette.hovered),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.corner_radius = round;
        state.expansion = 0.0;
    }
    widgets.noninteractive.corner_radius = round;
    widgets.inactive.bg_stroke = Stroke::new(1.0, palette.line);
    widgets.inactive.fg_stroke = Stroke::new(1.0, palette.strong);
    widgets.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));
    widgets.hovered.fg_stroke = Stroke::new(1.5, palette.strong);
    widgets.active.bg_stroke = Stroke::new(1.0, accent);
    widgets.active.fg_stroke = Stroke::new(2.0, palette.strong);
    widgets.open.bg_stroke = Stroke::new(1.0, palette.line);
    widgets.open.fg_stroke = Stroke::new(1.0, palette.strong);
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WCAG contrast ratio between two opaque colors.
    fn contrast(a: Color32, b: Color32) -> f32 {
        fn luminance(color: Color32) -> f32 {
            let channel = |c: u8| {
                let c = f32::from(c) / 255.0;
                if c <= 0.039_28 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        }
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn status_colors_are_readable_on_both_palettes() {
        for theme in [Theme::Dark, Theme::Light] {
            let visuals = visuals(theme);
            for kind in [Tone::Good, Tone::Bad, Tone::Warning] {
                for background in [visuals.window_fill, canvas(&visuals)] {
                    let ratio = contrast(tone(&visuals, kind), background);
                    // 3:1 is the WCAG minimum for graphics and large text.
                    assert!(ratio >= 3.0, "{theme:?} {kind:?}: {ratio}");
                }
            }
        }
    }

    #[test]
    fn text_is_readable_on_both_palettes() {
        for theme in [Theme::Dark, Theme::Light] {
            let visuals = visuals(theme);
            for background in [visuals.panel_fill, visuals.window_fill] {
                let ratio = contrast(visuals.text_color(), background);
                assert!(ratio >= 4.5, "{theme:?}: {ratio}");
            }
        }
    }
}
