// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The graph: the library's layout turned into scene units, drawn on the
//! canvas, and clickable.
//!
//! The library decides which node goes in which layer and column, and which
//! edges close a cycle; this module only turns that into rectangles and
//! curves. egui draws
//! text as text, never as markup, so a label cannot inject anything.

use std::collections::HashMap;

use eframe::egui::{
    self,
    epaint::{CubicBezierShape, Shadow},
    vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2,
};
use opsecmap::{Layout, Node, ResourceId, RouteId};

use crate::editor::Editor;
use crate::flow::{self, Canvas};
use crate::panels::{describe, role_name};
use crate::theme;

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

/// The graph's state between frames: the canvas's view, and which map it
/// last fitted.
#[derive(Debug, Default)]
pub struct GraphView {
    canvas: Canvas,
    generation: u64,
}

impl GraphView {
    /// Shows the map's graph on a canvas that pans and zooms. A click on a
    /// resource moves it to its next role in the scenario.
    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        if editor.generation() != self.generation {
            self.generation = editor.generation();
            self.canvas.fit_at_once();
        }
        let content = flow::bounds(picture_size(editor.layout()));
        let (_, clicked) = self.canvas.show(ui, content, |ui| {
            let rects = place(editor.layout(), Pos2::ZERO);
            let hit = interact(ui, &rects, editor);
            draw(ui, editor, &rects, hit.hovered.as_ref());
            hit.clicked
        });
        if let Some(id) = clicked {
            editor.cycle_role(&id);
        }
    }
}

/// What the pointer and the keyboard did to the nodes in this frame.
#[derive(Debug, Default)]
pub struct Hit {
    /// The node under the pointer, or with keyboard focus.
    pub hovered: Option<Node>,
    /// The resource clicked, or activated with the keyboard.
    pub clicked: Option<ResourceId>,
}

/// Makes every node respond: resources are buttons that change the
/// scenario, routes show their full text. Screen readers get the same text
/// as the tooltip.
pub fn interact(ui: &Ui, rects: &HashMap<Node, Rect>, editor: &Editor) -> Hit {
    let mut hit = Hit::default();
    for (node, rect) in rects {
        let response = match node {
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
                if response.clicked() {
                    hit.clicked = Some(id.clone());
                }
                response.on_hover_text(summary)
            }
            Node::Route(id) => ui
                .interact(*rect, ui.scope_id().with(("route", id)), Sense::hover())
                .on_hover_text(route_summary(editor, id)),
        };
        if response.hovered() || response.has_focus() {
            hit.hovered = Some(node.clone());
        }
    }
    hit
}

/// Draws the edges, then the nodes over their ends. The edges of `hovered`
/// are highlighted, so its prerequisites and what it unlocks stand out.
pub fn draw(ui: &Ui, editor: &Editor, rects: &HashMap<Node, Rect>, hovered: Option<&Node>) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    let accent = theme::accent(visuals);
    let quiet = visuals.weak_text_color().gamma_multiply(0.8);

    // Highlighted edges last, so they cross over the others.
    let mut edges: Vec<_> = editor.layout().edges().iter().collect();
    edges.sort_by_key(|edge| Some(&edge.from) == hovered || Some(&edge.to) == hovered);
    for edge in edges {
        let (Some(&from), Some(&to)) = (rects.get(&edge.from), rects.get(&edge.to)) else {
            continue;
        };
        let lit = Some(&edge.from) == hovered || Some(&edge.to) == hovered;
        let line = if lit {
            Stroke::new(2.5, accent)
        } else {
            Stroke::new(1.5, quiet)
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
        let back = if edge.reversed { 9.0 } else { -9.0 };
        painter.add(Shape::convex_polygon(
            vec![tip, tip + vec2(-5.0, back), tip + vec2(5.0, back)],
            line.color,
            Stroke::NONE,
        ));
    }

    for (node, rect) in rects {
        let lit = Some(node) == hovered;
        match node {
            Node::Resource(id) => resource_card(ui, editor, id, *rect, lit),
            Node::Route(id) => route_pill(ui, editor, id, *rect, lit),
        }
    }
}

/// A resource: a card with a shadow, a colored bar on the left for its
/// status, the status icon, the id and the label.
fn resource_card(ui: &Ui, editor: &Editor, id: &ResourceId, rect: Rect, lit: bool) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    let (icon, _, tone) = describe(&editor.status(id));
    let color = theme::tone(visuals, tone);
    let label = editor.map().find(id).map_or("", |r| r.label());
    let round = CornerRadius::same(8);

    let shadow = Shadow {
        offset: [0, 2],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(if visuals.dark_mode { 110 } else { 30 }),
    };
    painter.add(shadow.as_shape(rect, round));
    let border = if lit {
        Stroke::new(2.0, theme::accent(visuals))
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    painter.rect(rect, round, visuals.window_fill, border, StrokeKind::Inside);
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(5.0, rect.height())),
        CornerRadius {
            nw: 8,
            sw: 8,
            ne: 0,
            se: 0,
        },
        color,
    );

    let badge = rect.left_center() + vec2(24.0, 0.0);
    painter.circle_filled(badge, 11.0, color.gamma_multiply(0.18));
    painter.text(
        badge,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(13.0),
        color,
    );
    let left = rect.left() + 42.0;
    painter.text(
        Pos2::new(left, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        shorten(id.as_str(), 16),
        FontId::monospace(12.0),
        visuals.strong_text_color(),
    );
    painter.text(
        Pos2::new(left, rect.bottom() - 13.0),
        Align2::LEFT_CENTER,
        shorten(label, 18),
        FontId::proportional(11.0),
        visuals.weak_text_color(),
    );
}

/// A route: fully round, so it looks different from a resource even
/// without color.
fn route_pill(ui: &Ui, editor: &Editor, id: &RouteId, rect: Rect, lit: bool) {
    let visuals = ui.visuals();
    let label = editor.map().find_route(id).map_or("", |r| r.label());
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the height is 30 px"
    )]
    let round = CornerRadius::same((rect.height() / 2.0) as u8);
    let border = if lit {
        Stroke::new(2.0, theme::accent(visuals))
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    ui.painter().rect(
        rect,
        round,
        visuals.faint_bg_color,
        border,
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        shorten(if label.is_empty() { id.as_str() } else { label }, 18),
        FontId::proportional(11.0),
        visuals.text_color(),
    );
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
        assert_eq!(describe(&editor.status(&resource_id("email"))).0, "✔");
    }

    #[test]
    fn the_graph_draws_without_a_window() {
        let mut editor = chain();
        let mut view = GraphView::default();
        let context = egui::Context::default();
        for _ in 0..2 {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                view.show(ui, &mut editor);
                let rects = place(editor.layout(), Pos2::ZERO);
                assert_eq!(rects.len(), 3);
                let hit = interact(ui, &rects, &editor);
                assert!(hit.clicked.is_none());
                draw(ui, &editor, &rects, hit.hovered.as_ref());
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn a_new_map_is_fitted_again() {
        let mut editor = chain();
        let mut view = GraphView::default();
        let context = egui::Context::default();
        let frame = |editor: &mut Editor, view: &mut GraphView| {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| view.show(ui, editor));
            output.textures_delta.clear();
        };
        frame(&mut editor, &mut view);
        assert_eq!(view.generation, 0);
        editor.replace_map(opsecmap::DependencyMap::new());
        frame(&mut editor, &mut view);
        assert_eq!(view.generation, editor.generation());
        assert_ne!(view.generation, 0);
    }

    fn resource_id(id: &str) -> ResourceId {
        ResourceId::new(id.to_string()).unwrap()
    }
}
