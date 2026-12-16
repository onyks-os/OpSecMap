// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The graph: the library's layout turned into pixels, drawn, and clickable.
//!
//! The library decides which node goes in which layer and column, and which
//! edges close a cycle; this module only turns that into rectangles and
//! curves, as `desktop/src/lib/graph.js` does for the preview. egui draws
//! text as text, never as markup, so a label cannot inject anything.

use std::collections::HashMap;

use eframe::egui::{
    self, epaint::CubicBezierShape, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2,
};
use opsecmap::{Layout, Node, ResourceId, RouteId};

use crate::editor::Editor;
use crate::panels::{describe, role_name};

/// The box of a resource.
pub const RESOURCE: Vec2 = vec2(168.0, 44.0);
/// The box of a route, smaller: a route is a step, not a thing to protect.
pub const ROUTE: Vec2 = vec2(136.0, 30.0);
/// The space between two columns (x) and two layers (y).
pub const GAP: Vec2 = vec2(32.0, 60.0);
/// The empty margin around the picture.
pub const PADDING: f32 = 20.0;

/// Pixels between the centers of two neighboring columns.
const COLUMN: f32 = RESOURCE.x + GAP.x;
/// Pixels between the centers of two neighboring layers.
const ROW: f32 = RESOURCE.y + GAP.y;

fn size(node: &Node) -> Vec2 {
    match node {
        Node::Resource(_) => RESOURCE,
        Node::Route(_) => ROUTE,
    }
}

/// Columns in the widest layer, at least 1.
fn widest(layout: &Layout) -> usize {
    let mut columns: HashMap<usize, usize> = HashMap::new();
    for placed in layout.nodes() {
        *columns.entry(placed.layer).or_default() += 1;
    }
    columns.values().copied().max().unwrap_or(0).max(1)
}

/// The rectangle of every node, with the picture's top-left corner at
/// `origin`. Layers go down, columns go right, and each layer is centered on
/// the widest one: a layer of 1 node under a layer of 2 sits halfway between
/// them.
#[must_use]
pub fn place(layout: &Layout, origin: Pos2) -> HashMap<Node, Rect> {
    let mut columns: HashMap<usize, usize> = HashMap::new();
    for placed in layout.nodes() {
        *columns.entry(placed.layer).or_default() += 1;
    }
    let widest = widest(layout);
    layout
        .nodes()
        .iter()
        .map(|placed| {
            let in_layer = columns.get(&placed.layer).copied().unwrap_or(0);
            #[allow(
                clippy::cast_precision_loss,
                reason = "a map has far fewer than 2^23 nodes"
            )]
            let (shift, column, layer) = (
                (widest - in_layer) as f32 * COLUMN / 2.0,
                placed.position as f32,
                placed.layer as f32,
            );
            let center = Pos2::new(
                origin.x + PADDING + RESOURCE.x / 2.0 + shift + column * COLUMN,
                origin.y + PADDING + RESOURCE.y / 2.0 + layer * ROW,
            );
            let rect = Rect::from_center_size(center, size(&placed.node));
            (placed.node.clone(), rect)
        })
        .collect()
}

/// The size of the whole picture, margins included. Never zero, so an empty
/// map still gets a small empty area.
#[must_use]
pub fn picture_size(layout: &Layout) -> Vec2 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a map has far fewer than 2^23 nodes"
    )]
    let (columns, layers) = (widest(layout) as f32, layout.layer_count().max(1) as f32);
    vec2(
        2.0 * PADDING + columns * COLUMN - GAP.x,
        2.0 * PADDING + layers * ROW - GAP.y,
    )
}

/// The four points of the curve from `from` to `to`: from the bottom of
/// `from` to the top of `to`, or, for an edge that closes a cycle, from the
/// top of `from` back up to the bottom of `to`.
#[must_use]
pub fn curve(from: Rect, to: Rect, reversed: bool) -> [Pos2; 4] {
    let (start, end) = if reversed {
        (from.center_top(), to.center_bottom())
    } else {
        (from.center_bottom(), to.center_top())
    };
    let bend = vec2(0.0, (end.y - start.y) / 2.0);
    [start, start + bend, end - bend, end]
}

/// Shortens `text` to at most `max` characters, ending with "…" if cut.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut short: String = text.chars().take(max.saturating_sub(1)).collect();
        short.push('…');
        short
    }
}

/// Draws the map's graph and returns where each node is, for the clicks.
pub fn draw(ui: &mut Ui, editor: &Editor) -> HashMap<Node, Rect> {
    let layout = editor.layout();
    let (response, painter) = ui.allocate_painter(picture_size(layout), Sense::hover());
    let rects = place(layout, response.rect.min);
    let visuals = ui.visuals();
    let line = Stroke::new(1.5, visuals.text_color());

    // Edges first, so the boxes cover their ends.
    for edge in layout.edges() {
        let (Some(&from), Some(&to)) = (rects.get(&edge.from), rects.get(&edge.to)) else {
            continue;
        };
        let points = curve(from, to, edge.reversed);
        let bezier =
            CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, line);
        if edge.reversed {
            painter.extend(Shape::dashed_line(
                &bezier.flatten(Some(0.5)),
                line,
                6.0,
                4.0,
            ));
        } else {
            painter.add(bezier);
        }
        // The arrowhead points along the last part of the curve: down, or up
        // for a reversed edge.
        let tip = points[3];
        let back = if edge.reversed { 8.0 } else { -8.0 };
        painter.add(Shape::convex_polygon(
            vec![tip, tip + vec2(-5.0, back), tip + vec2(5.0, back)],
            visuals.text_color(),
            Stroke::NONE,
        ));
    }

    let fill = visuals.extreme_bg_color;
    let text = visuals.strong_text_color();
    for (node, rect) in &rects {
        match node {
            Node::Resource(id) => {
                let (icon, _, color) = describe(&editor.status(id));
                let label = editor.map().find(id).map_or("", |r| r.label());
                painter.rect(
                    *rect,
                    CornerRadius::same(6),
                    fill,
                    Stroke::new(2.0, color),
                    StrokeKind::Inside,
                );
                painter.text(
                    rect.left_center() + vec2(8.0, 0.0),
                    Align2::LEFT_CENTER,
                    icon,
                    FontId::proportional(16.0),
                    color,
                );
                painter.text(
                    rect.center_top() + vec2(8.0, 13.0),
                    Align2::CENTER_CENTER,
                    shorten(id.as_str(), 18),
                    FontId::monospace(12.0),
                    text,
                );
                painter.text(
                    rect.center_bottom() + vec2(8.0, -13.0),
                    Align2::CENTER_CENTER,
                    shorten(label, 20),
                    FontId::proportional(11.0),
                    visuals.text_color(),
                );
            }
            Node::Route(id) => {
                let label = editor.map().find_route(id).map_or("", |r| r.label());
                // Fully round: a route looks different from a resource even
                // without color.
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "the height is 30 px"
                )]
                let round = CornerRadius::same((rect.height() / 2.0) as u8);
                painter.rect(
                    *rect,
                    round,
                    fill,
                    Stroke::new(1.0, visuals.text_color()),
                    StrokeKind::Inside,
                );
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    shorten(if label.is_empty() { id.as_str() } else { label }, 18),
                    FontId::proportional(11.0),
                    text,
                );
            }
        }
    }
    rects
}

/// Makes every resource clickable: a click moves it to its next role in the
/// scenario, and the editor evaluates again. Hovering any node shows its full
/// text, which the box may have shortened.
pub fn handle_clicks(ui: &Ui, rects: &HashMap<Node, Rect>, editor: &mut Editor) {
    let mut clicked: Option<ResourceId> = None;
    for (node, rect) in rects {
        match node {
            Node::Resource(id) => {
                // The id must be the same in every frame: egui finds the
                // node's hover and focus state by it.
                let response =
                    ui.interact(*rect, ui.scope_id().with(("resource", id)), Sense::click());
                let (icon, status, _) = describe(&editor.status(id));
                let label = editor.map().find(id).map_or("", |r| r.label());
                let role = role_name(editor.role(id));
                let summary = format!(
                    "{}: {}\n{} {}\nscenario: {}\nclick to change the scenario",
                    id.as_str(),
                    label,
                    icon,
                    status,
                    role
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, summary.clone())
                });
                if response.hovered() || response.has_focus() {
                    ui.painter().rect_stroke(
                        rect.expand(3.0),
                        CornerRadius::same(8),
                        Stroke::new(2.0, ui.visuals().selection.stroke.color),
                        StrokeKind::Outside,
                    );
                }
                if response.clicked() {
                    clicked = Some(id.clone());
                }
                response.on_hover_text(summary);
            }
            Node::Route(id) => {
                let response =
                    ui.interact(*rect, ui.scope_id().with(("route", id)), Sense::hover());
                response.on_hover_text(route_summary(editor, id));
            }
        }
    }
    if let Some(id) = clicked {
        editor.cycle_role(&id);
    }
}

fn route_summary(editor: &Editor, id: &RouteId) -> String {
    match editor.map().find_route(id) {
        Some(route) => {
            let needs: Vec<&str> = route
                .prerequisites()
                .iter()
                .map(ResourceId::as_str)
                .collect();
            format!(
                "{}: {}\nreaches {} with all of: {}",
                id.as_str(),
                route.label(),
                route.target().as_str(),
                needs.join(", ")
            )
        }
        None => id.as_str().to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Role;
    use opsecmap::layout;

    /// email is reached from phone by route r: three layers, one column.
    fn chain() -> Editor {
        let mut editor = Editor::default();
        editor.add_resource("email", "Test email").unwrap();
        editor.add_resource("phone", "Test phone").unwrap();
        let phone = ResourceId::new("phone".to_string()).unwrap();
        editor
            .add_route("r", "email", &[phone], "Test route")
            .unwrap();
        editor
    }

    fn resource(id: &str) -> Node {
        Node::Resource(ResourceId::new(id.to_string()).unwrap())
    }

    #[test]
    fn layers_go_down_and_columns_go_right() {
        let editor = chain();
        let rects = place(editor.layout(), Pos2::ZERO);
        let route = Node::Route(RouteId::new("r".to_string()).unwrap());
        let (phone, r, email) = (
            rects[&resource("phone")],
            rects[&route],
            rects[&resource("email")],
        );
        assert!(phone.center().y < r.center().y && r.center().y < email.center().y);
        assert!((phone.center().x - email.center().x).abs() < f32::EPSILON);
        assert_eq!(r.size(), ROUTE);
        assert_eq!(phone.size(), RESOURCE);
        assert_eq!(phone.min, Pos2::new(PADDING, PADDING));
    }

    #[test]
    fn a_narrow_layer_is_centered_on_the_widest_one() {
        // a and b are both reached from c: c in one layer, a and b below.
        let mut editor = Editor::default();
        for id in ["a", "b", "c"] {
            editor.add_resource(id, "Test").unwrap();
        }
        let c = ResourceId::new("c".to_string()).unwrap();
        editor
            .add_route("ra", "a", std::slice::from_ref(&c), "Test")
            .unwrap();
        editor.add_route("rb", "b", &[c], "Test").unwrap();
        let rects = place(editor.layout(), Pos2::ZERO);
        let (a, b, c) = (
            rects[&resource("a")],
            rects[&resource("b")],
            rects[&resource("c")],
        );
        assert!(((b.center().x - a.center().x).abs() - COLUMN).abs() < 0.01);
        assert!((c.center().x - f32::midpoint(a.center().x, b.center().x)).abs() < 0.01);
        let size = picture_size(editor.layout());
        assert!(size.x >= a.max.x.max(b.max.x) && size.y >= a.max.y);
    }

    #[test]
    fn the_origin_moves_every_node() {
        let editor = chain();
        let at_zero = place(editor.layout(), Pos2::ZERO);
        let moved = place(editor.layout(), Pos2::new(100.0, 50.0));
        for (node, rect) in &at_zero {
            assert_eq!(moved[node], rect.translate(vec2(100.0, 50.0)));
        }
    }

    #[test]
    fn a_reversed_edge_leaves_from_the_top_and_points_back_up() {
        let upper = Rect::from_center_size(Pos2::new(100.0, 50.0), RESOURCE);
        let lower = Rect::from_center_size(Pos2::new(100.0, 154.0), RESOURCE);
        let down = curve(upper, lower, false);
        assert_eq!(
            (down[0], down[3]),
            (upper.center_bottom(), lower.center_top())
        );
        let back = curve(lower, upper, true);
        assert_eq!(
            (back[0], back[3]),
            (lower.center_top(), upper.center_bottom())
        );
    }

    #[test]
    fn an_empty_map_gives_a_small_empty_picture() {
        let empty = layout(&opsecmap::DependencyMap::new());
        assert!(place(&empty, Pos2::ZERO).is_empty());
        let size = picture_size(&empty);
        assert!(size.x > 0.0 && size.y > 0.0);
    }

    #[test]
    fn shorten_cuts_characters_not_bytes() {
        assert_eq!(shorten("email", 10), "email");
        assert_eq!(shorten("ééééé", 3), "éé…");
    }

    #[test]
    fn a_click_cycles_the_role() {
        let mut editor = chain();
        let phone = ResourceId::new("phone".to_string()).unwrap();
        editor.cycle_role(&phone);
        assert_eq!(editor.role(&phone), Role::Initial);
        assert_eq!(describe(&editor.status(&resource_id("email"))).0, "✓");
    }

    #[test]
    fn the_graph_draws_without_a_window() {
        let mut editor = chain();
        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            let rects = draw(ui, &editor);
            assert_eq!(rects.len(), 3);
            handle_clicks(ui, &rects, &mut editor);
        });
        output.textures_delta.clear();
    }

    fn resource_id(id: &str) -> ResourceId {
        ResourceId::new(id.to_string()).unwrap()
    }
}
