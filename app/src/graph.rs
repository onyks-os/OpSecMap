// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The graph: the library's layout turned into scene units, drawn on the
//! canvas, and clickable.
//!
//! The library decides which node goes in which layer and column, and which
//! edges close a cycle; this module only turns that into rectangles and
//! curves. egui draws text as text, never as markup, so a label cannot inject anything.

use std::collections::HashMap;
use std::fmt::Write as _;

use eframe::egui::{
    self,
    epaint::{CubicBezierShape, Shadow},
    vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2,
};
use opsecmap::{BlockedRoute, DocumentationCoverage, Edge, Layout, Node, ResourceId, RouteId};

use crate::editor::{Editor, Role, RouteState};
use crate::examples::{Example, EXAMPLES};
use crate::panels::{coverage_name, describe, role_name};
use crate::templates::{Template, FEATURED, TEMPLATES};
use crate::theme::{self, Tone};
use egui_rflow::{self as flow, Canvas, Motion};

/// The box of a resource.
pub const RESOURCE: Vec2 = vec2(168.0, 44.0);
/// The box of a route: a step, not a thing to protect. Room for two rows of
/// its name.
pub const ROUTE: Vec2 = vec2(168.0, 40.0);
/// The width of a route's name inside its box.
const ROUTE_TEXT: f32 = 140.0;
/// Where a resource's ID and label start, from the left of its box, and how
/// much of the box they can fill.
const CARD_TEXT: f32 = 42.0;
const CARD_TEXT_WIDTH: f32 = RESOURCE.x - CARD_TEXT - 6.0;
/// The space between two columns (x) and two layers (y).
pub const GAP: Vec2 = vec2(32.0, 60.0);
/// The empty margin around the picture.
pub const PADDING: f32 = 20.0;

/// Pixels between the centers of two neighboring layers.
const ROW: f32 = RESOURCE.y + GAP.y;

fn size(node: &Node) -> Vec2 {
    match node {
        Node::Resource(_) => RESOURCE,
        Node::Route(_) => ROUTE,
    }
}

/// A place an edge passes through on its way: the edge's ends and the layer.
pub type Bend = (Node, Node, usize);

/// The middle of every column of every layer, from the picture's left edge,
/// and the width of the widest layer. A place kept for an edge has no width
/// of its own; each layer is centered on the widest one.
fn columns(layout: &Layout) -> (Vec<Vec<f32>>, f32) {
    let mut layers: Vec<Vec<f32>> = vec![Vec::new(); layout.layer_count()];
    let nodes = layout
        .nodes()
        .iter()
        .map(|p| (p.layer, p.position, RESOURCE.x));
    let bends = layout.edges().iter().flat_map(|edge| &edge.via);
    for (layer, position, width) in nodes.chain(bends.map(|w| (w.layer, w.position, 0.0))) {
        let widths = &mut layers[layer];
        if widths.len() <= position {
            widths.resize(position + 1, 0.0);
        }
        widths[position] = width;
    }
    let total = |widths: &[f32]| widths.iter().map(|width| width + GAP.x).sum::<f32>() - GAP.x;
    let widest = layers.iter().map(|w| total(w)).fold(RESOURCE.x, f32::max);
    for widths in &mut layers {
        let mut left = PADDING + (widest - total(widths)) / 2.0;
        for width in widths {
            let middle = left + *width / 2.0;
            left += *width + GAP.x;
            *width = middle;
        }
    }
    (layers, widest)
}

/// The middle of `layer`, from the picture's top edge.
fn row(layer: usize) -> f32 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a map has far fewer than 2^23 nodes"
    )]
    let layer = layer as f32;
    PADDING + RESOURCE.y / 2.0 + layer * ROW
}

/// The rectangle of every node, with the picture's top-left corner at
/// `origin`. Layers go down, columns go right, and each layer is centered on
/// the widest one: a layer of 1 node under a layer of 2 sits halfway between
/// them.
#[must_use]
pub fn place(layout: &Layout, origin: Pos2) -> HashMap<Node, Rect> {
    let (columns, _) = columns(layout);
    layout
        .nodes()
        .iter()
        .map(|placed| {
            let center = origin + vec2(columns[placed.layer][placed.position], row(placed.layer));
            let rect = Rect::from_center_size(center, size(&placed.node));
            (placed.node.clone(), rect)
        })
        .collect()
}

/// The places where edges pass between the nodes of a layer, as [`place`]
/// for nodes: lines as high as a resource.
#[must_use]
pub fn bends(layout: &Layout, origin: Pos2) -> HashMap<Bend, Rect> {
    let (columns, _) = columns(layout);
    let mut bends = HashMap::new();
    for edge in layout.edges() {
        for w in &edge.via {
            let center = origin + vec2(columns[w.layer][w.position], row(w.layer));
            let rect = Rect::from_center_size(center, vec2(0.0, RESOURCE.y));
            bends.insert((edge.from.clone(), edge.to.clone(), w.layer), rect);
        }
    }
    bends
}

/// The places `edge` passes through, in order.
#[must_use]
pub fn through(edge: &Edge, bends: &HashMap<Bend, Rect>) -> Vec<Rect> {
    edge.via
        .iter()
        .filter_map(|w| bends.get(&(edge.from.clone(), edge.to.clone(), w.layer)))
        .copied()
        .collect()
}

/// The size of the whole picture, margins included. Never zero, so an empty
/// map still gets a small empty area.
#[must_use]
pub fn picture_size(layout: &Layout) -> Vec2 {
    let last = layout.layer_count().saturating_sub(1);
    vec2(
        2.0 * PADDING + columns(layout).1,
        row(last) + RESOURCE.y / 2.0 + PADDING,
    )
}

/// The graph's state between frames.
#[derive(Debug, Default)]
pub struct GraphView {
    canvas: Canvas,
    /// The map last fitted in view, by the editor's generation.
    generation: u64,
    /// The resource a connection is being dragged from.
    linking: Option<ResourceId>,
    /// The name being typed in the small box over the canvas.
    naming: Option<Naming>,
    /// Where each node is drawn while it glides to a new place.
    motion: Motion<Node>,
    /// The same for the places edges pass through.
    bends: Motion<Bend>,
    /// The search box, while it is open.
    search: Option<Search>,
}

/// Ctrl+F: the shortcut of Edit › Find.
pub const FIND: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);

/// The search box over the canvas, and which match is shown.
#[derive(Debug, Default)]
struct Search {
    text: String,
    /// The match shown, counted from 0 in layout order.
    current: usize,
    /// The node the view last glided to, so it glides once per match.
    shown: Option<Node>,
    focus: bool,
}

/// The nodes whose label or ID contains `text`, ignoring case, in layout
/// order: top to bottom, left to right. Nothing for an empty text.
#[must_use]
pub fn find(editor: &Editor, text: &str) -> Vec<Node> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return Vec::new();
    }
    let hit = |id: &str, label: &str| {
        id.to_lowercase().contains(&text) || label.to_lowercase().contains(&text)
    };
    let mut nodes: Vec<_> = editor.layout().nodes().iter().collect();
    nodes.sort_by_key(|placed| (placed.layer, placed.position));
    nodes
        .into_iter()
        .filter(|placed| match &placed.node {
            Node::Resource(id) => hit(id.as_str(), editor.map().find(id).map_or("", |r| r.label())),
            Node::Route(id) => hit(
                id.as_str(),
                editor.map().find_route(id).map_or("", |r| r.label()),
            ),
        })
        .map(|placed| placed.node.clone())
        .collect()
}

/// What a name typed over the canvas is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    NewResource,
    Resource(ResourceId),
    Route(RouteId),
}

/// The small box where a name is typed, and where it shows on screen.
#[derive(Debug)]
struct Naming {
    what: Named,
    at: Pos2,
    text: String,
    focus: bool,
}

/// A change chosen while the map is borrowed for drawing, applied after.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    CycleRole(ResourceId),
    SetRole(ResourceId, Role),
    SetCoverage(ResourceId, DocumentationCoverage),
    Connect(ResourceId, ResourceId),
    AddPrerequisite(RouteId, ResourceId),
    RemovePrerequisite(RouteId, ResourceId),
    RemoveResource(ResourceId),
    RemoveRoute(RouteId),
    /// Open the name box at a screen position, with a text to start from.
    Name(Named, Pos2, String),
    /// Adds the account's customer support as a way in.
    AddSupport(ResourceId),
    Template(&'static Template),
    Example(&'static Example),
    Fit,
}

impl GraphView {
    /// The zoom, 1 being 100 %.
    #[cfg(test)]
    pub fn zoom(&self) -> f32 {
        self.canvas.zoom()
    }

    /// Shows the map's graph on a canvas that pans and zooms, and lets the
    /// user edit the map on it:
    ///
    /// * a click on a resource moves it to its next role in the scenario;
    /// * a double click on the background adds a resource;
    /// * dragging from a resource to another adds a route between them, and
    ///   dragging it onto a route adds it to the route's prerequisites;
    /// * a right click opens a menu with everything else; F2 renames the
    ///   node that has keyboard focus.
    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        if editor.generation() != self.generation {
            self.generation = editor.generation();
            self.canvas.fit_at_once();
            self.linking = None;
            self.naming = None;
            self.search = None;
            self.motion.reset();
            self.bends.reset();
        }
        if ui.input_mut(|i| i.consume_shortcut(&FIND)) {
            self.open_search();
        }
        let found = self.found(editor);
        let content = flow::bounds(picture_size(editor.layout()));
        let linking = self.linking.clone();
        let (motion, bends) = (&mut self.motion, &mut self.bends);
        let area = ui.available_rect_before_wrap();
        let (background, (mut actions, linking)) = self.canvas.show(ui, content, |ui| {
            let (now, animate) = (ui.input(|i| i.time), ui.style().animation_time > 0.0);
            let (frames, moving) = motion.update(&place(editor.layout(), Pos2::ZERO), now, animate);
            let targets = self::bends(editor.layout(), Pos2::ZERO);
            let (bends, bending) = bends.update(&targets, now, animate);
            let bends: HashMap<Bend, Rect> = bends
                .into_iter()
                .map(|(bend, frame)| (bend, frame.rect))
                .collect();
            if moving || bending {
                ui.ctx().request_repaint();
            }
            let rects: HashMap<Node, Rect> = frames
                .iter()
                .map(|(node, frame)| (node.clone(), frame.rect))
                .collect();
            let opacity: HashMap<Node, f32> = frames
                .into_iter()
                .map(|(node, frame)| (node, frame.opacity))
                .collect();
            let mut actions = Vec::new();
            let hit = interact(ui, &rects, editor, linking, &mut actions);
            draw(
                ui,
                editor,
                &rects,
                &bends,
                hit.lit.as_ref().or(found.as_ref()),
                &opacity,
            );
            if let (Some(from), Some(pointer)) = (&hit.linking, scene_pointer(ui)) {
                if let Some(from) = rects.get(&Node::Resource(from.clone())) {
                    draw_link(ui, *from, pointer);
                }
            }
            (actions, hit.linking)
        });
        self.linking = linking;

        let pointer = ui.ctx().pointer_interact_pos().unwrap_or(area.center());
        if background.double_clicked() {
            actions.push(Action::Name(Named::NewResource, pointer, String::new()));
        }
        background.context_menu(|ui| background_menu(ui, pointer, &mut actions));
        // F shows the whole map, unless a text field has the keyboard.
        if !ui.ctx().text_edit_focused()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F))
        {
            actions.push(Action::Fit);
        }

        if editor.map().is_empty() {
            empty_card(ui, area, &mut actions);
        }
        for action in actions {
            self.apply(ui, editor, action);
        }
        self.name_box(ui, editor);
        self.search_box(ui, editor, area);
        self.glide_to_match(ui, editor);
    }

    /// Opens the search box, or puts the keyboard back in it.
    pub fn open_search(&mut self) {
        self.search.get_or_insert_with(Search::default).focus = true;
    }

    /// The match shown now, if the search box is open and anything matches.
    fn found(&self, editor: &Editor) -> Option<Node> {
        let search = self.search.as_ref()?;
        let matches = find(editor, &search.text);
        matches.get(search.current % matches.len().max(1)).cloned()
    }

    /// Glides to the match shown, once each time it changes.
    fn glide_to_match(&mut self, ui: &Ui, editor: &Editor) {
        let found = self.found(editor);
        let Some(search) = &mut self.search else {
            return;
        };
        if found == search.shown {
            return;
        }
        search.shown.clone_from(&found);
        if let Some(rect) = found.and_then(|node| place(editor.layout(), Pos2::ZERO).remove(&node))
        {
            self.canvas.show_rect(ui, rect);
        }
    }

    /// The search box at the top right of the canvas. Typing searches;
    /// Enter shows the next match and Shift+Enter the one before; Escape or
    /// the cross closes it.
    fn search_box(&mut self, ui: &Ui, editor: &Editor, area: Rect) {
        let Some(search) = &mut self.search else {
            return;
        };
        let count = find(editor, &search.text).len();
        let mut close = false;
        egui::Area::new(ui.scope_id().with("search"))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(area.right_top() + vec2(-12.0, 40.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let label = ui.label("Find");
                        let field = ui
                            .add(
                                egui::TextEdit::singleline(&mut search.text)
                                    .hint_text("name or ID")
                                    .desired_width(180.0),
                            )
                            .labelled_by(label.id);
                        if search.focus {
                            field.request_focus();
                            search.focus = false;
                        }
                        if field.changed() {
                            search.current = 0;
                        }
                        let enter =
                            field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let back = ui.input(|i| i.modifiers.shift);
                        let step = |search: &mut Search, forward: bool| {
                            if count > 0 {
                                search.current = if forward {
                                    (search.current + 1) % count
                                } else {
                                    (search.current + count - 1) % count
                                };
                            }
                        };
                        if enter {
                            step(search, !back);
                            search.focus = true;
                        }
                        let status = match count {
                            _ if search.text.trim().is_empty() => String::new(),
                            0 => "no match".to_string(),
                            _ => format!("{} of {count}", search.current % count + 1),
                        };
                        ui.label(status);
                        let more = count > 1;
                        if ui
                            .add_enabled(more, egui::Button::new("⏶"))
                            .on_hover_text("Previous match (Shift+Enter)")
                            .clicked()
                        {
                            step(search, false);
                        }
                        if ui
                            .add_enabled(more, egui::Button::new("⏷"))
                            .on_hover_text("Next match (Enter)")
                            .clicked()
                        {
                            step(search, true);
                        }
                        if ui.button("✕").on_hover_text("Close (Escape)").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.search = None;
        }
    }

    /// Opens the name box for a new resource at `at`, on the screen.
    pub fn new_resource(&mut self, at: Pos2) {
        self.naming = Some(Naming {
            what: Named::NewResource,
            at,
            text: String::new(),
            focus: true,
        });
    }

    fn apply(&mut self, ui: &Ui, editor: &mut Editor, action: Action) {
        // A refused change keeps its message in the editor, shown at the top.
        let _ = match action {
            Action::CycleRole(id) => {
                editor.cycle_role(&id);
                Ok(())
            }
            Action::SetRole(id, role) => {
                editor.set_role(&id, role);
                Ok(())
            }
            Action::SetCoverage(id, coverage) => editor.set_coverage(&id, coverage),
            Action::Connect(from, to) => editor.connect(&from, &to),
            Action::AddPrerequisite(route, resource) => editor.add_prerequisite(&route, &resource),
            Action::RemovePrerequisite(route, resource) => {
                editor.remove_prerequisite(&route, &resource)
            }
            Action::RemoveResource(id) => editor.remove_resource(&id),
            Action::RemoveRoute(id) => editor.remove_route(&id),
            Action::Name(what, at, text) => {
                self.naming = Some(Naming {
                    what,
                    at,
                    text,
                    focus: true,
                });
                Ok(())
            }
            Action::AddSupport(account) => editor.add_support(&account),
            Action::Template(template) => editor.apply_template(template).map(drop),
            Action::Example(example) => {
                editor.open_example(example);
                Ok(())
            }
            Action::Fit => {
                self.canvas.fit(ui);
                Ok(())
            }
        };
    }

    /// The small box where a name is typed. Enter or OK applies it; Escape
    /// or Cancel closes it. A refused name keeps the box open, with the
    /// library's message at the top of the window.
    fn name_box(&mut self, ui: &Ui, editor: &mut Editor) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let title = match &naming.what {
            Named::NewResource => "New resource".to_string(),
            Named::Resource(id) => format!("Rename resource {}", id.as_str()),
            Named::Route(id) => format!("Rename route {}", id.as_str()),
        };
        let mut done = None;
        egui::Area::new(ui.scope_id().with("name box"))
            .order(egui::Order::Foreground)
            .fixed_pos(naming.at)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let label = ui.strong(title);
                    let field = ui
                        .add(
                            egui::TextEdit::singleline(&mut naming.text)
                                .hint_text("Name")
                                .desired_width(220.0),
                        )
                        .labelled_by(label.id);
                    if naming.focus {
                        field.request_focus();
                        naming.focus = false;
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        done = Some(true);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            done = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            done = Some(false);
                        }
                    });
                });
            });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            done = Some(false);
        }
        match done {
            Some(true) => {
                let name = naming.text.trim();
                let named = match &naming.what {
                    Named::NewResource => editor.create_resource(name).map(drop),
                    Named::Resource(id) => editor.rename(id, name),
                    Named::Route(id) => editor.rename_route(id, name),
                };
                if named.is_ok() {
                    self.naming = None;
                } else {
                    naming.focus = true;
                }
            }
            Some(false) => self.naming = None,
            None => {}
        }
    }
}

/// The menu of the empty background; `pointer` is where a new resource goes.
fn background_menu(ui: &mut Ui, pointer: Pos2, actions: &mut Vec<Action>) {
    if ui.button("New resource…").clicked() {
        actions.push(Action::Name(Named::NewResource, pointer, String::new()));
    }
    ui.menu_button("Add from a template", |ui| {
        for template in TEMPLATES {
            if ui
                .button(template.label)
                .on_hover_text(template.summary)
                .clicked()
            {
                actions.push(Action::Template(template));
            }
        }
    });
    if ui
        .add(egui::Button::new("Show the whole map").shortcut_text("F"))
        .clicked()
    {
        actions.push(Action::Fit);
    }
}

/// The card in the middle of an empty canvas: the main templates as
/// buttons, and the other ways to start.
fn empty_card(ui: &Ui, canvas: Rect, actions: &mut Vec<Action>) {
    egui::Area::new(ui.scope_id().with("empty card"))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(canvas.center())
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(20)
                .show(ui, |ui| {
                    ui.set_max_width(460.0);
                    ui.heading("See it in a minute");
                    ui.label("Two made-up maps that go wrong, and how to fix them.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        for example in EXAMPLES {
                            let text = egui::RichText::new(example.label).strong();
                            let button = egui::Button::new(text).min_size(vec2(220.0, 34.0));
                            if ui.add(button).on_hover_text(example.summary).clicked() {
                                actions.push(Action::Example(example));
                            }
                        }
                    });
                    ui.add_space(14.0);
                    ui.heading("Or start from what you have");
                    ui.colored_label(
                        theme::tone(ui.visuals(), Tone::Warning),
                        "⚠ Use made-up names for now, not your real accounts: nobody independent \
                         has reviewed the encryption yet.",
                    );
                    ui.label(
                        "Pick an account or a device: it comes with its usual ways in, and \
                         what they need. Rename or remove anything later.",
                    );
                    ui.add_space(8.0);
                    egui::Grid::new("templates")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            for (n, template) in TEMPLATES[..FEATURED].iter().enumerate() {
                                let text = egui::RichText::new(template.label).strong();
                                let button = egui::Button::new(text).min_size(vec2(220.0, 34.0));
                                if ui.add(button).on_hover_text(template.summary).clicked() {
                                    actions.push(Action::Template(template));
                                }
                                if n % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                    ui.add_space(8.0);
                    ui.weak(
                        "Or double-click anywhere to add a resource of your own, or open a \
                         map from the File menu. The Add menu has more templates.",
                    );
                });
        });
}

/// The pointer's position in scene units, if it is over the window.
fn scene_pointer(ui: &Ui) -> Option<Pos2> {
    let pointer = ui.ctx().pointer_latest_pos()?;
    Some(
        ui.ctx()
            .layer_transform_from_global(ui.layer_id())
            .map_or(pointer, |from_global| from_global * pointer),
    )
}

/// Where `rect`, in scene units, is on the screen.
fn on_screen(ui: &Ui, rect: Rect) -> Rect {
    ui.ctx()
        .layer_transform_to_global(ui.layer_id())
        .map_or(rect, |to_global| to_global * rect)
}

/// The node under `point`, if any.
fn node_at(rects: &HashMap<Node, Rect>, point: Pos2) -> Option<Node> {
    rects
        .iter()
        .find(|(_, rect)| rect.contains(point))
        .map(|(node, _)| node.clone())
}

/// What happened to the nodes in this frame.
#[derive(Debug, Default)]
pub struct Hit {
    /// The node to highlight: under the pointer, with keyboard focus, or
    /// where a connection being dragged would land.
    pub lit: Option<Node>,
    /// The resource a connection is being dragged from, after this frame.
    pub linking: Option<ResourceId>,
}

/// Makes every node respond, and pushes the changes the user chose onto
/// `actions`. Resources are buttons; routes too, for their menu. Screen
/// readers get the same text as the tooltip.
pub fn interact(
    ui: &Ui,
    rects: &HashMap<Node, Rect>,
    editor: &Editor,
    linking: Option<ResourceId>,
    actions: &mut Vec<Action>,
) -> Hit {
    let mut hit = Hit {
        linking,
        ..Hit::default()
    };
    let pointer = scene_pointer(ui);
    // Tab moves through the nodes as they read: layer by layer, top down,
    // left to right in each layer. A HashMap's order would change each run.
    let mut placed: Vec<_> = editor.layout().nodes().iter().collect();
    placed.sort_by_key(|placed| (placed.layer, placed.position));
    for (node, rect) in placed
        .into_iter()
        .filter_map(|placed| rects.get(&placed.node).map(|rect| (&placed.node, rect)))
    {
        // The id must be the same in every frame: egui finds the node's
        // hover and focus state by it.
        let response = match node {
            Node::Resource(id) => {
                let response = ui.interact(
                    *rect,
                    ui.scope_id().with(("resource", id)),
                    Sense::click_and_drag(),
                );
                resource_response(ui, editor, id, *rect, &response, actions);
                if response.drag_started() {
                    hit.linking = Some(id.clone());
                }
                if response.drag_stopped() {
                    if let Some(target) = pointer.and_then(|p| node_at(rects, p)) {
                        actions.extend(link(id, &target));
                    }
                    hit.linking = None;
                }
                response
            }
            Node::Route(id) => {
                let response =
                    ui.interact(*rect, ui.scope_id().with(("route", id)), Sense::click());
                route_response(ui, editor, id, *rect, &response, actions);
                response
            }
        };
        if hit.linking.is_none() && (response.hovered() || response.has_focus()) {
            hit.lit = Some(node.clone());
        }
    }
    if hit.linking.is_some() {
        hit.lit = pointer.and_then(|p| node_at(rects, p));
    }
    hit
}

/// The change that dropping a connection from `from` onto `target` makes.
fn link(from: &ResourceId, target: &Node) -> Option<Action> {
    match target {
        Node::Resource(to) if to != from => Some(Action::Connect(from.clone(), to.clone())),
        Node::Resource(_) => None,
        Node::Route(route) => Some(Action::AddPrerequisite(route.clone(), from.clone())),
    }
}

fn resource_response(
    ui: &Ui,
    editor: &Editor,
    id: &ResourceId,
    rect: Rect,
    response: &egui::Response,
    actions: &mut Vec<Action>,
) {
    let (icon, status, _) = describe(&editor.status(id), editor);
    let resource = editor.map().find(id);
    let label = resource.map_or("", |r| r.label());
    let role = editor.role(id);
    let summary = format!(
        "{}: {}\n{} {}\nscenario: {}\nclick to change the scenario, drag to another \
         resource to connect them, right-click for more",
        id.as_str(),
        label,
        icon,
        status,
        role_name(role)
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, summary.clone()));
    if response.clicked() {
        actions.push(Action::CycleRole(id.clone()));
    }
    let rename = Action::Name(
        Named::Resource(id.clone()),
        on_screen(ui, rect).left_bottom(),
        label.to_string(),
    );
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::F2)) {
        actions.push(rename.clone());
    }
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
        actions.push(Action::RemoveResource(id.clone()));
    }
    response.context_menu(|ui| {
        if ui
            .add(egui::Button::new("Rename…").shortcut_text("F2"))
            .clicked()
        {
            actions.push(rename.clone());
        }
        ui.menu_button("Scenario", |ui| {
            for option in [Role::NotAssumed, Role::Initial, Role::Excluded] {
                if ui.radio(role == option, role_name(option)).clicked() {
                    actions.push(Action::SetRole(id.clone(), option));
                }
            }
        });
        let coverage =
            resource.map_or(DocumentationCoverage::Unknown, opsecmap::Resource::coverage);
        ui.menu_button("Documentation", |ui| {
            for option in [
                DocumentationCoverage::Unknown,
                DocumentationCoverage::Incomplete,
                DocumentationCoverage::Complete,
            ] {
                if ui
                    .radio(coverage == option, coverage_name(option))
                    .clicked()
                {
                    actions.push(Action::SetCoverage(id.clone(), option));
                }
            }
        });
        support_menu(ui, id, actions);
        ui.separator();
        if ui
            .add(egui::Button::new("Remove").shortcut_text("Del"))
            .clicked()
        {
            actions.push(Action::RemoveResource(id.clone()));
        }
    });
    if !response.dragged() {
        response.clone().on_hover_ui(|ui| {
            ui.label(summary);
            let groups = editor.map().groups().iter();
            for group in groups.filter(|group| group.members().contains(id)) {
                ui.label(format!("kept together in: {}", group.name()));
            }
            // Computed only for the node under the pointer.
            let lost = editor.lost_with(id);
            if !lost.is_empty() {
                let text = format!("if you lose it, you also lose: {}", editor.labels_of(&lost));
                ui.colored_label(theme::tone(ui.visuals(), Tone::Warning), text);
            }
        });
    }
}

/// Customer support as a way in. The words come before the button: a support
/// that would not really help makes a map look safer than it is.
fn support_menu(ui: &mut Ui, id: &ResourceId, actions: &mut Vec<Action>) {
    ui.menu_button("Customer support", |ui| {
        ui.set_max_width(260.0);
        ui.label(
            "Only if you know that they give access back, and what they ask for. It starts \
             with an ID document: change it to what they really ask.",
        );
        if ui.button("Add as a way in").clicked() {
            actions.push(Action::AddSupport(id.clone()));
        }
    });
}

fn route_response(
    ui: &Ui,
    editor: &Editor,
    id: &RouteId,
    rect: Rect,
    response: &egui::Response,
    actions: &mut Vec<Action>,
) {
    let summary = route_summary(editor, id);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, summary.clone()));
    let route = editor.map().find_route(id);
    let rename = Action::Name(
        Named::Route(id.clone()),
        on_screen(ui, rect).left_bottom(),
        route.map_or("", |r| r.label()).to_string(),
    );
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::F2)) {
        actions.push(rename.clone());
    }
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
        actions.push(Action::RemoveRoute(id.clone()));
    }
    response.context_menu(|ui| {
        if ui
            .add(egui::Button::new("Rename…").shortcut_text("F2"))
            .clicked()
        {
            actions.push(rename.clone());
        }
        if let Some(route) = route {
            ui.menu_button("Stop needing", |ui| {
                for prerequisite in route.prerequisites() {
                    let name = editor
                        .map()
                        .find(prerequisite)
                        .map_or(prerequisite.as_str(), |r| r.label());
                    if ui.button(name).clicked() {
                        actions.push(Action::RemovePrerequisite(id.clone(), prerequisite.clone()));
                    }
                }
            });
        }
        ui.separator();
        if ui
            .add(egui::Button::new("Remove route").shortcut_text("Del"))
            .clicked()
        {
            actions.push(Action::RemoveRoute(id.clone()));
        }
    });
    response.clone().on_hover_text(summary);
}

/// The connection being dragged: a dashed curve from the resource to the
/// pointer.
fn draw_link(ui: &Ui, from: Rect, tip: Pos2) {
    let accent = theme::accent(ui.visuals());
    let stroke = Stroke::new(2.0, accent);
    let start = from.center_bottom();
    let bend = vec2(0.0, ((tip.y - start.y) / 2.0).abs().max(30.0));
    let bezier = CubicBezierShape::from_points_stroke(
        [start, start + bend, tip - bend, tip],
        false,
        Color32::TRANSPARENT,
        stroke,
    );
    let painter = ui.painter();
    painter.extend(Shape::dashed_line(
        &bezier.flatten(Some(0.5)),
        stroke,
        6.0,
        4.0,
    ));
    painter.circle_filled(tip, 4.0, accent);
}

/// Draws the edges, then the nodes over their ends. The edges of `hovered`
/// are highlighted, so its prerequisites and what it unlocks stand out.
///
/// `bends` holds the places long edges pass through. A route that cannot be
/// taken in the scenario has a faint edge to its target.
///
/// `opacity` fades nodes that just appeared, and their edges; a node it
/// does not list is opaque.
pub fn draw(
    ui: &Ui,
    editor: &Editor,
    rects: &HashMap<Node, Rect>,
    bends: &HashMap<Bend, Rect>,
    hovered: Option<&Node>,
    opacity: &HashMap<Node, f32>,
) {
    let opaque = |node: &Node| opacity.get(node).copied().unwrap_or(1.0);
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
        let shut = match &edge.from {
            Node::Route(id) => is_shut(editor, id),
            Node::Resource(_) => false,
        };
        let line = if lit {
            Stroke::new(2.5, accent)
        } else if shut {
            Stroke::new(1.5, quiet.gamma_multiply(0.4))
        } else {
            Stroke::new(1.5, quiet)
        };
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(opaque(&edge.from).min(opaque(&edge.to)));
        flow::edge_through(
            &painter,
            from,
            &through(edge, bends),
            to,
            edge.reversed,
            line,
        );
    }

    for (node, rect) in rects {
        let lit = Some(node) == hovered;
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(opaque(node));
        match node {
            Node::Resource(id) => resource_card(ui, &painter, editor, id, *rect, lit),
            Node::Route(id) => route_pill(ui, &painter, editor, id, *rect, lit),
        }
    }
}

/// A resource: a card with a shadow, a colored bar on the left for its
/// status, the status icon, the id and the label.
fn resource_card(
    ui: &Ui,
    painter: &egui::Painter,
    editor: &Editor,
    id: &ResourceId,
    rect: Rect,
    lit: bool,
) {
    let visuals = ui.visuals();
    let (icon, _, tone) = describe(&editor.status(id), editor);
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
    flow::text(
        painter,
        badge,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(13.0),
        color,
    );
    let left = rect.left() + CARD_TEXT;
    flow::wrapped_text(
        painter,
        Pos2::new(left, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        id.as_str(),
        FontId::monospace(12.0),
        visuals.strong_text_color(),
        CARD_TEXT_WIDTH,
        1,
    );
    flow::wrapped_text(
        painter,
        Pos2::new(left, rect.bottom() - 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        visuals.weak_text_color(),
        CARD_TEXT_WIDTH,
        1,
    );
}

/// Whether the scenario says `route` cannot be taken, or may not be.
#[must_use]
pub fn is_shut(editor: &Editor, route: &RouteId) -> bool {
    editor
        .route_state(route)
        .is_some_and(|(state, _)| state != RouteState::Open)
}

/// The outline of a fully round box, from its top right corner clockwise and
/// back to it.
fn pill_outline(rect: Rect) -> Vec<Pos2> {
    const STEPS: u8 = 16;
    let radius = rect.height() / 2.0;
    let (left, right) = (rect.left() + radius, rect.right() - radius);
    let mut points = Vec::new();
    for (x, start) in [(right, -0.25), (left, 0.25)] {
        for step in 0..=STEPS {
            let turn = start + 0.5 * f32::from(step) / f32::from(STEPS);
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            points.push(Pos2::new(x, rect.center().y) + radius * vec2(cos, sin));
        }
    }
    points.extend(points.first().copied());
    points
}

/// A route: fully round, so it looks different from a resource even
/// without color. A dashed outline says that the scenario closes it, or may;
/// a sign on its corner, that it goes in a circle.
fn route_pill(
    ui: &Ui,
    painter: &egui::Painter,
    editor: &Editor,
    id: &RouteId,
    rect: Rect,
    lit: bool,
) {
    let visuals = ui.visuals();
    let label = editor.map().find_route(id).map_or("", |r| r.label());
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the height is 40 px"
    )]
    let round = CornerRadius::same((rect.height() / 2.0) as u8);
    let border = if lit {
        Stroke::new(2.0, theme::accent(visuals))
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    let state = editor.route_state(id).map(|(state, _)| state);
    let tone = match state {
        Some(RouteState::Closed) => Some(Tone::Bad),
        Some(RouteState::Unknown) => Some(Tone::Warning),
        Some(RouteState::Open) | None => None,
    };
    if let (Some(tone), false) = (tone, lit) {
        painter.rect_filled(rect, round, visuals.faint_bg_color);
        let line = Stroke::new(1.5, theme::tone(visuals, tone));
        painter.extend(Shape::dashed_line(
            &pill_outline(rect.shrink(0.75)),
            line,
            5.0,
            4.0,
        ));
    } else {
        painter.rect(
            rect,
            round,
            visuals.faint_bg_color,
            border,
            StrokeKind::Inside,
        );
    }
    flow::wrapped_text(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        if label.is_empty() { id.as_str() } else { label },
        FontId::proportional(11.0),
        if tone == Some(Tone::Bad) {
            visuals.weak_text_color()
        } else {
            visuals.text_color()
        },
        ROUTE_TEXT,
        2,
    );
    if editor.circular().iter().any(|found| found.route() == id) {
        let color = theme::tone(visuals, Tone::Warning);
        let corner = rect.right_top() + vec2(-14.0, 2.0);
        painter.circle(corner, 9.0, visuals.window_fill, Stroke::new(1.0, color));
        flow::text(
            painter,
            corner,
            Align2::CENTER_CENTER,
            "⚠",
            FontId::proportional(11.0),
            color,
        );
    }
}

/// Why a route that goes in a circle does not help.
#[must_use]
pub fn circle(editor: &Editor, found: &BlockedRoute) -> String {
    let target = editor.label_of(found.target());
    format!(
        "goes in a circle: it needs {}, which depends on {target} itself",
        editor.labels_of(found.missing())
    )
}

fn route_summary(editor: &Editor, id: &RouteId) -> String {
    match editor.map().find_route(id) {
        Some(route) => {
            let mut summary = format!(
                "{}: {}\nreaches {} with all of: {}",
                id.as_str(),
                route.label(),
                editor.label_of(route.target()),
                editor.labels_of(route.prerequisites())
            );
            match editor.route_state(id) {
                Some((RouteState::Open, _)) => summary.push_str("\nopen in this scenario"),
                Some((RouteState::Unknown, missing)) => {
                    let _ = write!(
                        summary,
                        "\nnot known to be open: no documented way to {}",
                        editor.labels_of(missing)
                    );
                }
                Some((RouteState::Closed, missing)) => {
                    let _ = write!(summary, "\nclosed: missing {}", editor.labels_of(missing));
                }
                None => {}
            }
            if let Some(found) = editor.circular().iter().find(|found| found.route() == id) {
                let _ = write!(summary, "\n⚠ {}", circle(editor, found));
            }
            summary
        }
        None => id.as_str().to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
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
        assert!(((b.center().x - a.center().x).abs() - RESOURCE.x - GAP.x).abs() < 0.01);
        assert!((c.center().x - f32::midpoint(a.center().x, b.center().x)).abs() < 0.01);
        let size = picture_size(editor.layout());
        assert!(size.x >= a.max.x.max(b.max.x) && size.y >= a.max.y);
    }

    #[test]
    fn long_edges_pass_beside_the_nodes_of_every_layer() {
        let mut editor = Editor::default();
        for template in ["email", "bank", "cloud"] {
            let template = crate::templates::find(template).expect("template");
            editor.apply_template(template).unwrap();
        }
        let rects = place(editor.layout(), Pos2::ZERO);
        let bends = bends(editor.layout(), Pos2::ZERO);
        assert!(!bends.is_empty(), "the example has edges that skip layers");
        for (bend, place) in &bends {
            let near = place.expand2(vec2(GAP.x / 2.0, 0.0));
            for (node, rect) in &rects {
                assert!(!near.intersects(*rect), "{bend:?} runs into {node:?}");
            }
        }
        for edge in editor.layout().edges() {
            assert_eq!(through(edge, &bends).len(), edge.via.len());
        }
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
    fn an_empty_map_gives_a_small_empty_picture() {
        let empty = layout(&opsecmap::DependencyMap::new());
        assert!(place(&empty, Pos2::ZERO).is_empty());
        let size = picture_size(&empty);
        assert!(size.x > 0.0 && size.y > 0.0);
    }

    #[test]
    fn a_click_cycles_the_role() {
        let mut editor = chain();
        let phone = ResourceId::new("phone".to_string()).unwrap();
        editor.cycle_role(&phone);
        assert_eq!(editor.role(&phone), Role::Initial);
        assert_eq!(
            describe(&editor.status(&resource_id("email")), &editor).0,
            "✔"
        );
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
                let mut actions = Vec::new();
                let hit = interact(ui, &rects, &editor, None, &mut actions);
                assert!(actions.is_empty() && hit.linking.is_none());
                let bends = bends(editor.layout(), Pos2::ZERO);
                draw(
                    ui,
                    &editor,
                    &rects,
                    &bends,
                    hit.lit.as_ref(),
                    &HashMap::new(),
                );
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
        editor.replace_map(
            opsecmap::DependencyMap::new(),
            &opsecmap::Scenario::default(),
        );
        frame(&mut editor, &mut view);
        assert_eq!(view.generation, editor.generation());
        assert_ne!(view.generation, 0);
    }

    #[test]
    fn dropping_a_connection_connects_or_adds_a_prerequisite() {
        let (phone, email) = (resource_id("phone"), resource_id("email"));
        let route = RouteId::new("r".to_string()).unwrap();
        assert_eq!(
            link(&phone, &Node::Resource(email.clone())),
            Some(Action::Connect(phone.clone(), email))
        );
        assert_eq!(
            link(&phone, &Node::Route(route.clone())),
            Some(Action::AddPrerequisite(route, phone.clone()))
        );
        assert_eq!(link(&phone, &Node::Resource(phone.clone())), None);
    }

    #[test]
    fn node_at_finds_the_node_under_a_point() {
        let editor = chain();
        let rects = place(editor.layout(), Pos2::ZERO);
        let phone = rects[&resource("phone")];
        assert_eq!(node_at(&rects, phone.center()), Some(resource("phone")));
        assert_eq!(node_at(&rects, Pos2::new(-50.0, -50.0)), None);
    }

    /// Runs one frame of the graph with `events` as the input, on an
    /// 800 × 600 screen.
    fn frame(
        context: &egui::Context,
        view: &mut GraphView,
        editor: &mut Editor,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events,
            ..egui::RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| view.show(ui, editor));
        output.textures_delta.clear();
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The center of `node` on the screen, as last drawn.
    fn center(view: &GraphView, editor: &Editor, node: &Node) -> Pos2 {
        let rects = place(editor.layout(), Pos2::ZERO);
        view.canvas.to_screen(rects[node].center())
    }

    #[test]
    fn dragging_from_a_resource_to_another_connects_them() {
        let context = egui::Context::default();
        let mut editor = chain();
        let mut view = GraphView::default();
        for _ in 0..3 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        let from = center(&view, &editor, &resource("email"));
        let to = center(&view, &editor, &resource("phone"));
        let mut events = vec![
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from + vec2(20.0, 20.0))],
            vec![egui::Event::PointerMoved(to)],
        ];
        for step in events.drain(..) {
            frame(&context, &mut view, &mut editor, step);
        }
        assert_eq!(view.linking, Some(resource_id("email")), "dragging");
        frame(&context, &mut view, &mut editor, vec![button(to, false)]);
        frame(&context, &mut view, &mut editor, Vec::new());
        assert_eq!(view.linking, None);
        let route = RouteId::new("email-to-phone".to_string()).unwrap();
        let added = editor
            .map()
            .find_route(&route)
            .expect("route added by the drag");
        assert_eq!(added.prerequisites(), [resource_id("email")]);
        assert_eq!(added.target(), &resource_id("phone"));
        // A drag is not a click: the role did not change.
        assert_eq!(editor.role(&resource_id("email")), Role::NotAssumed);
    }

    #[test]
    fn a_double_click_on_the_background_adds_a_named_resource() {
        let context = egui::Context::default();
        let mut editor = chain();
        let mut view = GraphView::default();
        for _ in 0..3 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        // Far from the nodes, still on the canvas.
        let empty = Pos2::new(780.0, 580.0);
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![egui::Event::PointerMoved(empty)],
        );
        for _ in 0..2 {
            frame(
                &context,
                &mut view,
                &mut editor,
                vec![button(empty, true), button(empty, false)],
            );
        }
        assert!(view.naming.is_some(), "the name box opened");
        frame(&context, &mut view, &mut editor, Vec::new());
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![egui::Event::Text("Test bank".to_string())],
        );
        frame(&context, &mut view, &mut editor, vec![enter]);
        frame(&context, &mut view, &mut editor, Vec::new());
        assert!(view.naming.is_none(), "the name box closed");
        let bank = editor.map().find(&resource_id("test-bank")).expect("added");
        assert_eq!(bank.label(), "Test bank");
    }

    #[test]
    fn a_double_click_on_an_empty_map_adds_a_resource_too() {
        let context = egui::Context::default();
        let mut editor = Editor::default();
        let mut view = GraphView::default();
        for _ in 0..3 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        // A corner, away from the card in the middle.
        let empty = Pos2::new(780.0, 580.0);
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![egui::Event::PointerMoved(empty)],
        );
        for _ in 0..2 {
            frame(
                &context,
                &mut view,
                &mut editor,
                vec![button(empty, true), button(empty, false)],
            );
        }
        assert!(view.naming.is_some(), "the name box opened");
    }

    #[test]
    fn an_empty_map_offers_templates_and_one_fills_it() {
        let context = egui::Context::default();
        let mut editor = Editor::default();
        let mut view = GraphView::default();
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut run = |events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| view.show(ui, &mut editor));
            output.textures_delta.clear();
            output.platform_output.events
        };
        for _ in 0..3 {
            run(Vec::new());
        }
        // Tab until the first template has the focus, as a keyboard user would.
        let reached = (0..12).any(|_| {
            run(vec![key(egui::Key::Tab)]).iter().any(|event| {
                matches!(event, egui::output::OutputEvent::FocusGained(info)
                    if info.label.as_deref() == Some("Email account"))
            })
        });
        assert!(reached, "the Email account button takes the focus");
        run(vec![key(egui::Key::Space)]);
        run(Vec::new());
        let email = crate::templates::find("email").expect("template");
        assert_eq!(
            editor.map().resources().len(),
            crate::templates::closure(email).len()
        );
    }

    #[test]
    fn tab_reaches_the_nodes_in_reading_order_and_space_activates_them() {
        let context = egui::Context::default();
        let mut editor = chain();
        let mut view = GraphView::default();
        for _ in 0..3 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // The four toolbar buttons come first, then the canvas's background,
        // then the top node: phone.
        for _ in 0..6 {
            frame(&context, &mut view, &mut editor, vec![key(egui::Key::Tab)]);
        }
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![key(egui::Key::Space)],
        );
        frame(&context, &mut view, &mut editor, Vec::new());
        assert_eq!(editor.role(&resource_id("phone")), Role::Initial);
    }

    #[test]
    fn delete_removes_the_focused_node_and_f_shows_the_whole_map() {
        let context = egui::Context::default();
        let mut editor = chain();
        let mut view = GraphView::default();
        for _ in 0..3 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // Phone has the focus, as in the test above; a route needs it, so
        // the library refuses, and says why.
        for _ in 0..6 {
            frame(&context, &mut view, &mut editor, vec![key(egui::Key::Tab)]);
        }
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![key(egui::Key::Delete)],
        );
        assert!(
            editor.error().is_some_and(|e| e.contains("used by routes")),
            "Delete tried to remove phone: {:?}",
            editor.error()
        );
        assert_eq!(editor.map().resources().len(), 2);

        // Zoomed in, F brings the whole map back in view.
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let fitted = view.canvas.zoom();
        let over = egui::Event::PointerMoved(Pos2::new(400.0, 300.0));
        frame(
            &context,
            &mut view,
            &mut editor,
            vec![over, egui::Event::Zoom(4.0)],
        );
        frame(&context, &mut view, &mut editor, Vec::new());
        assert!(view.canvas.zoom() > fitted * 1.5, "zoomed in");
        frame(&context, &mut view, &mut editor, vec![key(egui::Key::F)]);
        frame(&context, &mut view, &mut editor, Vec::new());
        assert!(
            (view.canvas.zoom() - fitted).abs() < 1e-3,
            "back to the fit"
        );
    }

    #[test]
    fn find_matches_labels_and_ids_in_layout_order_ignoring_case() {
        let editor = chain();
        assert_eq!(super::find(&editor, "PHONE"), vec![resource("phone")]);
        // "Test" is in every label: phone, then the route, then email.
        let all = super::find(&editor, "test");
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], resource("phone"));
        assert_eq!(all[2], resource("email"));
        assert_eq!(super::find(&editor, "  "), Vec::<Node>::new());
        assert_eq!(super::find(&editor, "nothing"), Vec::<Node>::new());
    }

    #[test]
    fn ctrl_f_opens_the_search_and_the_view_glides_to_the_match() {
        let context = egui::Context::default();
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let mut editor = chain();
        let mut view = GraphView::default();
        for _ in 0..2 {
            frame(&context, &mut view, &mut editor, Vec::new());
        }
        let ctrl_f = egui::Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        frame(&context, &mut view, &mut editor, vec![ctrl_f]);
        assert!(view.search.is_some(), "Ctrl+F opened the search box");
        assert!(context.text_edit_focused(), "the box has the keyboard");

        let typed = egui::Event::Text("email".to_string());
        frame(&context, &mut view, &mut editor, vec![typed]);
        frame(&context, &mut view, &mut editor, Vec::new());
        assert_eq!(view.found(&editor), Some(resource("email")));
        let email = place(editor.layout(), Pos2::ZERO)[&resource("email")];
        let center = view.canvas.to_screen(email.center());
        assert!(
            (center - Pos2::new(400.0, 300.0 + 20.0)).length() < 40.0,
            "email is near the middle of the canvas: {center:?}"
        );

        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&context, &mut view, &mut editor, vec![escape]);
        assert!(view.search.is_none(), "Escape closed it");
    }

    fn resource_id(id: &str) -> ResourceId {
        ResourceId::new(id.to_string()).unwrap()
    }
}
