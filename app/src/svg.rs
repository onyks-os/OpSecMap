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
use crate::graph::{picture_size, place};
use crate::panels::describe;
use crate::theme;
use egui_rflow::curve;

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
        let [a, b, c, d] = curve(from, to, edge.reversed);
        let dash = if edge.reversed {
            " stroke-dasharray=\"6 4\""
        } else {
            ""
        };
        let _ = writeln!(
            svg,
            "<path d=\"M{} {} C{} {} {} {} {} {}\" fill=\"none\" stroke=\"{EDGE}\" \
             stroke-width=\"1.5\"{dash}/>",
            n(a.x),
            n(a.y),
            n(b.x),
            n(b.y),
            n(c.x),
            n(c.y),
            n(d.x),
            n(d.y),
        );
        let back = if edge.reversed { 9.0 } else { -9.0 };
        let _ = writeln!(
            svg,
            "<polygon points=\"{},{} {},{} {},{}\" fill=\"{EDGE}\"/>",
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
                let (icon, status, tone) = describe(&editor.status(id));
                let color = hex(theme::tone(&light, tone));
                resource(&mut svg, rect, id.as_str(), label, icon, &status, &color);
            }
            Node::Route(id) => {
                let label = editor.map().find_route(id).map_or("", |r| r.label());
                route(&mut svg, rect, id.as_str(), label);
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
         <text x=\"{}\" y=\"{}\" font-size=\"13\" fill=\"{color}\" text-anchor=\"middle\" \
         dominant-baseline=\"central\">{}</text>\n\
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
        n(x + 24.0),
        n(y + h / 2.0),
        escape(icon),
        n(x + 42.0),
        n(y + 14.0),
        escape(&rows(id, 16, 1).concat()),
        n(x + 42.0),
        n(y + h - 13.0),
        escape(&rows(label, 21, 1).concat()),
    );
}

/// A route: a pill with its label on up to two rows, or its ID if it has none.
fn route(svg: &mut String, rect: Rect, id: &str, label: &str) {
    let rows = rows(if label.is_empty() { id } else { label }, 24, 2);
    let _ = write!(
        svg,
        "<g>\n<title>{}</title>\n\
         <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{ROUTE_FILL}\" \
         stroke=\"{BORDER}\"/>\n",
        escape(&format!("{id}: {label}")),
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

/// Text made safe inside XML: a label such as `<b>` stays text.
fn escape(text: &str) -> String {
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
    use crate::editor::Editor;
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
