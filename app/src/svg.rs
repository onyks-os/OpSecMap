// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The graph as an SVG picture, for printing or for a document.
//!
//! The picture is drawn from the same layout and the same shapes as the
//! graph on screen, always with the light palette, which prints well. Each
//! node carries its full text in a `<title>`, which viewers show on hover.
//! The picture is not encrypted: the File menu warns before writing it.

use std::fmt::Write as _;

use eframe::egui::{Color32, Rect, Visuals};
use opsecmap::Node;

use crate::editor::Editor;
use crate::editor::RouteState;
use crate::graph::{bends, circle, is_shut, picture_size, place, through};
use crate::panels::describe;
use crate::theme::{self, Tone};

const BACKGROUND: &str = "#ffffff";
const CARD: &str = "#ffffff";
const ROUTE_FILL: &str = "#f6f8fa";
const BORDER: &str = "#d0d7de";
const EDGE: &str = "#8c959f";
const TEXT: &str = "#1f2328";
const WEAK: &str = "#59636e";
/// The distance between two rows of a route's name.
const ROW: f32 = 13.0;
const FONT: &str = "system-ui, sans-serif";
const MONO: &str = "ui-monospace, monospace";

/// The map's graph as a complete SVG document.
#[must_use]
pub fn picture(editor: &Editor) -> String {
    let layout = editor.layout();
    let size = picture_size(layout);
    let rects = place(layout, eframe::egui::Pos2::ZERO);
    let bends = bends(layout, eframe::egui::Pos2::ZERO);
    let light = Visuals::light();
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\" font-family=\"{FONT}\">\n\
         <title>OpSecMap map</title>\n\
         <rect width=\"100%\" height=\"100%\" fill=\"{BACKGROUND}\"/>\n",
        w = n(size.x),
        h = n(size.y),
    );

    for edge in layout.edges() {
        let (Some(&from), Some(&to)) = (rects.get(&edge.from), rects.get(&edge.to)) else {
            continue;
        };
        let mut path = String::new();
        let mut d = to.center_top();
        for [a, b, c, end] in egui_rflow::path(from, &through(edge, &bends), to, edge.reversed) {
            if path.is_empty() {
                let _ = write!(path, "M{} {}", n(a.x), n(a.y));
            }
            let _ = write!(
                path,
                " C{} {} {} {} {} {}",
                n(b.x),
                n(b.y),
                n(c.x),
                n(c.y),
                n(end.x),
                n(end.y)
            );
            d = end;
        }
        let dash = if edge.reversed {
            " stroke-dasharray=\"6 4\""
        } else {
            ""
        };
        let faint = match &edge.from {
            Node::Route(id) if is_shut(editor, id) => " opacity=\"0.4\"",
            _ => "",
        };
        let _ = writeln!(
            svg,
            "<path d=\"{path}\" fill=\"none\" stroke=\"{EDGE}\" stroke-width=\"1.5\"{dash}{faint}/>",
        );
        let back = if edge.reversed { 9.0 } else { -9.0 };
        let _ = writeln!(
            svg,
            "<polygon points=\"{},{} {},{} {},{}\" fill=\"{EDGE}\"{faint}/>",
            n(d.x),
            n(d.y),
            n(d.x - 5.0),
            n(d.y + back),
            n(d.x + 5.0),
            n(d.y + back),
        );
    }

    // In layout order, so the same map always gives the same file.
    for placed in layout.nodes() {
        let Some(&rect) = rects.get(&placed.node) else {
            continue;
        };
        match &placed.node {
            Node::Resource(id) => {
                let label = editor.map().find(id).map_or("", |r| r.label());
                let (icon, status, tone) = describe(&editor.status(id), editor);
                let color = hex(theme::tone(&light, tone));
                resource(&mut svg, rect, id.as_str(), label, icon, &status, &color);
            }
            Node::Route(id) => {
                let label = editor.map().find_route(id).map_or("", |r| r.label());
                let line = match editor.route_state(id) {
                    Some((RouteState::Closed, _)) => Some(Tone::Bad),
                    Some((RouteState::Unknown, _)) => Some(Tone::Warning),
                    Some((RouteState::Open, _)) | None => None,
                }
                .map(|tone| hex(theme::tone(&light, tone)));
                let warning = editor
                    .circular()
                    .iter()
                    .find(|found| found.route() == id)
                    .map(|found| circle(editor, found));
                route(
                    &mut svg,
                    rect,
                    id.as_str(),
                    label,
                    line.as_deref(),
                    warning.as_deref(),
                );
            }
        }
    }
    svg.push_str("</svg>\n");
    svg
}

/// A resource card: border, status bar, icon, ID and label.
fn resource(
    svg: &mut String,
    rect: Rect,
    id: &str,
    label: &str,
    icon: &str,
    status: &str,
    color: &str,
) {
    let (x, y, w, h) = (rect.min.x, rect.min.y, rect.width(), rect.height());
    let _ = writeln!(
        svg,
        "<g>\n<title>{}</title>\n\
         <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{CARD}\" \
         stroke=\"{BORDER}\"/>\n\
         <path d=\"M{} {} V{} H{} A8 8 0 0 1 {} {} V{} A8 8 0 0 1 {} {} Z\" \
         fill=\"{color}\"/>\n\
         <circle cx=\"{}\" cy=\"{}\" r=\"11\" fill=\"{color}\" fill-opacity=\"0.18\"/>\n\
         {}\n\
         <text x=\"{}\" y=\"{}\" font-family=\"{MONO}\" font-size=\"12\" fill=\"{TEXT}\" \
         dominant-baseline=\"central\">{}</text>\n\
         <text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"{WEAK}\" \
         dominant-baseline=\"central\">{}</text>\n</g>",
        escape(&format!("{id}: {label}\n{status}")),
        n(x),
        n(y),
        n(w),
        n(h),
        // The bar: 5 wide, following the card's round left corners.
        n(x + 5.0),
        n(y),
        n(y + h),
        n(x + 8.0),
        n(x),
        n(y + h - 8.0),
        n(y + 8.0),
        n(x + 8.0),
        n(y),
        n(x + 24.0),
        n(y + h / 2.0),
        icon_shape(icon, x + 24.0, y + h / 2.0, color),
        n(x + 42.0),
        n(y + 14.0),
        escape(&rows(id, 16, 1).concat()),
        n(x + 42.0),
        n(y + h - 13.0),
        escape(&rows(label, 21, 1).concat()),
    );
}

/// A status icon as shapes, centered on `x` and `y`: the fonts of whoever
/// opens the picture may not have it.
fn icon_shape(icon: &str, x: f32, y: f32, color: &str) -> String {
    let at = format!(
        "transform=\"translate({} {})\" stroke=\"{color}\" stroke-width=\"2\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\"",
        n(x),
        n(y)
    );
    let shape = match icon {
        "✔" => "M-4.5 0.5 L-1.5 3.5 L4.5 -3.5",
        "✖" => "M-3.5 -3.5 L3.5 3.5 M3.5 -3.5 L-3.5 3.5",
        // A ring, a shaft and two teeth.
        "🔑" => "M0.5 0 A3 3 0 1 0 0.5 0.01 M0.5 0 H6 V2.5 M3.5 0 V2",
        // No entry: a ring and a bar.
        "⛔" => "M5.5 0 A5.5 5.5 0 1 0 5.5 0.01 M-2.5 0 H2.5",
        // A question mark is in every font.
        _ => {
            return format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"13\" fill=\"{color}\" \
                 text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                n(x),
                n(y),
                escape(icon)
            )
        }
    };
    format!("<path {at} d=\"{shape}\"/>")
}

/// A route: a pill with its label on up to two rows, or its ID if it has none.
/// `line` is the color of a route the scenario closes, drawn dashed, and
/// `warning` says why a route goes in a circle.
fn route(
    svg: &mut String,
    rect: Rect,
    id: &str,
    label: &str,
    line: Option<&str>,
    warning: Option<&str>,
) {
    let border = line.map_or_else(
        || format!("stroke=\"{BORDER}\""),
        |color| format!("stroke=\"{color}\" stroke-width=\"1.5\" stroke-dasharray=\"5 4\""),
    );
    let mut title = format!("{id}: {label}");
    if let Some(warning) = warning {
        let _ = write!(title, "\n{warning}");
    }
    let rows = rows(if label.is_empty() { id } else { label }, 24, 2);
    let _ = write!(
        svg,
        "<g>\n<title>{}</title>\n\
         <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{ROUTE_FILL}\" \
         {border}/>\n",
        escape(&title),
        n(rect.min.x),
        n(rect.min.y),
        n(rect.width()),
        n(rect.height()),
        n(rect.height() / 2.0),
    );
    let mut y = rect.center().y - if rows.len() > 1 { ROW / 2.0 } else { 0.0 };
    for row in &rows {
        let _ = writeln!(
            svg,
            "<text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"{TEXT}\" text-anchor=\"middle\" \
             dominant-baseline=\"central\">{}</text>",
            n(rect.center().x),
            n(y),
            escape(row),
        );
        y += ROW;
    }
    if warning.is_some() {
        let color = hex(theme::tone(&Visuals::light(), Tone::Warning));
        let _ = writeln!(
            svg,
            "<path transform=\"translate({} {})\" d=\"M0 -8 L9 7 H-9 Z M0 -3 V2 M0 4.4 V4.6\" \
             fill=\"{BACKGROUND}\" stroke=\"{color}\" stroke-width=\"1.5\" \
             stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
            n(rect.right() - 14.0),
            n(rect.top() + 2.0),
        );
    }
    svg.push_str("</g>\n");
}

/// `text` on at most `max` rows of `width` characters, broken between words
/// where it can be; the last row ends with "…" if there was more. The viewer
/// chooses the font, so the picture can only count characters.
fn rows(text: &str, width: usize, max: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut rest: Vec<char> = text.trim().chars().collect();
    while rest.len() > width && rows.len() + 1 < max {
        // A space just after the row still lets the whole row be used.
        let space = rest[..=width].iter().rposition(|c| *c == ' ');
        let cut = space.filter(|&at| at > 0).unwrap_or(width);
        rows.push(rest[..cut].iter().collect());
        rest = rest[cut..]
            .iter()
            .collect::<String>()
            .trim_start()
            .chars()
            .collect();
    }
    if rest.len() > width {
        rest.truncate(width.saturating_sub(1));
        rest.push('…');
    }
    rows.push(rest.into_iter().collect());
    rows
}

/// A number with at most one decimal, and none when it is whole.
fn n(value: f32) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// Text made safe inside XML and HTML: a label such as `<b>` stays text.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Control characters other than newline and tab are not allowed
            // in XML 1.0, even escaped.
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{escape, picture, rows};
    use crate::editor::{Editor, Role};
    use opsecmap::ResourceId;

    fn example() -> Editor {
        let mut editor = Editor::default();
        editor
            .add_resource("email", "Test <email> & \"co\"")
            .expect("add must work");
        editor
            .add_resource("phone", "Test phone")
            .expect("add must work");
        let phone = ResourceId::new("phone".to_string()).expect("valid ID");
        editor
            .add_route("login", "email", &[phone], "Test login")
            .expect("add must work");
        editor
    }

    #[test]
    fn the_picture_has_every_node_and_edge() {
        let svg = picture(&example());
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.ends_with("</svg>\n"));
        assert_eq!(svg.matches("<g>").count(), 3, "two resources and a route");
        assert_eq!(
            svg.matches("fill=\"none\"").count(),
            2,
            "phone to login to email"
        );
        assert!(svg.contains(">Test login<"));
    }

    #[test]
    fn closed_and_circular_routes_are_marked() {
        let mut editor = example();
        let id = |name: &str| ResourceId::new(name.to_string()).expect("valid ID");
        assert!(!picture(&editor).contains("stroke-dasharray"));

        editor
            .add_route("reset", "phone", &[id("email")], "Test reset")
            .expect("add must work");
        editor
            .add_resource("key", "Test key")
            .expect("add must work");
        editor
            .add_route("by-key", "phone", &[id("key")], "Test key route")
            .expect("add must work");
        editor.set_role(&id("key"), Role::Excluded);
        editor.set_role(&id("email"), Role::Initial);
        let svg = picture(&editor);
        assert!(svg.contains("stroke-dasharray=\"5 4\""), "by-key is closed");
        assert!(svg.contains("goes in a circle: it needs Test &lt;email&gt;"));
        // Icons are shapes: a font without them must not matter.
        for icon in ["✔", "✖", "🔑", "⛔", "⚠"] {
            assert!(!svg.contains(icon), "{icon} is text");
        }
    }

    #[test]
    fn labels_cannot_break_out_of_the_text() {
        let svg = picture(&example());
        assert!(!svg.contains("<email>"));
        assert!(svg.contains("Test &lt;email&gt; &amp; &quot;co&quot;"));
        assert_eq!(escape("a\u{0}b\nc"), "ab\nc");
    }

    #[test]
    fn long_names_fill_the_rows_and_are_cut_by_characters() {
        assert_eq!(rows("email", 10, 2), ["email"]);
        assert_eq!(
            rows("Sign in with password and SMS code", 24, 2),
            ["Sign in with password", "and SMS code"]
        );
        assert_eq!(rows("one two three", 7, 1), ["one tw…"]);
        assert_eq!(rows("one two three four", 7, 2), ["one two", "three …"]);
        assert_eq!(rows("ééééé", 3, 2), ["ééé", "éé"]);
        assert_eq!(rows("ééééé", 3, 1), ["éé…"]);
        assert_eq!(rows("", 3, 2), [""]);
    }

    #[test]
    fn the_same_map_gives_the_same_picture() {
        assert_eq!(picture(&example()), picture(&example()));
    }

    #[test]
    fn an_empty_map_gives_an_empty_picture() {
        let svg = picture(&Editor::default());
        assert!(!svg.contains("<g>"));
        assert!(svg.ends_with("</svg>\n"));
    }
}
