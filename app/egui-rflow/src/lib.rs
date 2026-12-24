// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A canvas for node graphs that pans and zooms, built on [`egui::Scene`].
//!
//! It depends only on egui. It was written for OpSecMap's desktop app and
//! lives in its repository until its API settles.
//!
//! What it adds to `Scene`:
//!
//! * a toolbar to zoom out, zoom in, go back to 100 % and fit the content,
//!   reachable with Tab like any other button;
//! * view changes that glide instead of jumping, unless the user turned
//!   animations off (`Style::animation_time` set to zero);
//! * a dotted background that moves with the content, so panning is visible
//!   even over empty space;
//! * fitting the content when asked, never zooming in past 100 % to do so;
//! * [`Motion`], which makes nodes glide to their new place when the layout
//!   changes, and fade in when they are new.
//!
//! Inside, the content is drawn in *scene units*: one unit is one point at
//! 100 % zoom. Dragging the background pans; Ctrl with the scroll wheel, or a
//! pinch on a touchpad, zooms around the pointer; the scroll wheel alone pans.
//!
//! # Example
//!
//! Two nodes that glide when they move. Keep the [`Canvas`] and the
//! [`Motion`] between frames, in the app's state:
//!
//! ```
//! use std::collections::HashMap;
//!
//! use egui::{pos2, vec2, Rect};
//! use egui_rflow::{bounds, Canvas, Motion};
//!
//! struct Graph {
//!     canvas: Canvas,
//!     motion: Motion<&'static str>,
//! }
//!
//! impl Graph {
//!     fn ui(&mut self, ui: &mut egui::Ui) {
//!         // Where each node belongs, in scene units, from any layout.
//!         let places = HashMap::from([
//!             ("a", Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 40.0))),
//!             ("b", Rect::from_min_size(pos2(0.0, 120.0), vec2(120.0, 40.0))),
//!         ]);
//!         let motion = &mut self.motion;
//!         self.canvas.show(ui, bounds(vec2(120.0, 160.0)), |ui| {
//!             let now = ui.input(|input| input.time);
//!             let animate = ui.style().animation_time > 0.0;
//!             let (drawn, moving) = motion.update(&places, now, animate);
//!             if moving {
//!                 ui.ctx().request_repaint();
//!             }
//!             for (name, node) in drawn {
//!                 let mut painter = ui.painter().clone();
//!                 painter.multiply_opacity(node.opacity);
//!                 painter.rect_filled(node.rect, 6.0, ui.visuals().widgets.inactive.bg_fill);
//!                 let _ = name; // draw a label, sense clicks on node.rect…
//!             }
//!         });
//!     }
//! }
//!
//! # let mut graph = Graph { canvas: Canvas::default(), motion: Motion::default() };
//! # let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| graph.ui(ui));
//! # output.textures_delta.clear();
//! ```

use std::collections::HashMap;
use std::hash::Hash;

use egui::{vec2, Align, Layout, Pos2, Rangef, Rect, Response, Shape, Ui, Vec2};

/// How far the view zooms out and in.
pub const ZOOM: Rangef = Rangef { min: 0.2, max: 2.5 };
/// Seconds a view change takes.
const GLIDE: f32 = 0.3;
/// Each zoom button press multiplies or divides the zoom by this.
const STEP: f32 = 1.25;
/// Room kept around the content when it is fitted, in scene units.
const MARGIN: f32 = 32.0;
/// Distance between the dots of the background, in scene units.
const DOT_SPACING: f32 = 24.0;
/// Past this many dots the spacing doubles, so zooming far out stays fast.
const MAX_DOTS: f32 = 6_000.0;

/// A view change in progress: from one view to another, started at a time.
#[derive(Debug, Clone, Copy)]
struct Glide {
    from: Rect,
    to: Rect,
    start: f64,
}

/// The canvas's state, kept between frames.
#[derive(Debug)]
pub struct Canvas {
    /// The part of the scene in view, as `egui::Scene` keeps it.
    view: Rect,
    /// The screen rectangle the canvas had in the last frame.
    screen: Rect,
    /// The content's bounds in the last frame, in scene units.
    content: Rect,
    glide: Option<Glide>,
    /// Fit the content in the next frame, at once.
    fit_next: bool,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            view: Rect::NOTHING,
            screen: Rect::NOTHING,
            content: Rect::NOTHING,
            glide: None,
            fit_next: true,
        }
    }
}

/// The zoom at which `view` fills `screen`: 1.0 is 100 %.
fn zoom_of(view: Rect, screen: Rect) -> f32 {
    (screen.size() / view.size()).min_elem()
}

/// The view that shows `content` whole and centered on `screen`, at 100 %
/// or less.
#[must_use]
pub fn fitted(content: Rect, screen: Rect) -> Rect {
    let content = content.expand(MARGIN);
    let zoom = ZOOM.clamp(zoom_of(content, screen).min(1.0));
    Rect::from_center_size(content.center(), screen.size() / zoom)
}

/// The view around the same center as `view`, at `zoom`, within [`ZOOM`].
#[must_use]
pub fn zoomed(view: Rect, screen: Rect, zoom: f32) -> Rect {
    Rect::from_center_size(view.center(), screen.size() / ZOOM.clamp(zoom))
}

/// Eases a glide out: fast at first, slow at the end. `t` goes from 0 to 1.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn lerp(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t))
}

impl Canvas {
    /// Fits the content in the next frame, without gliding: for a map that
    /// was just opened.
    pub fn fit_at_once(&mut self) {
        self.fit_next = true;
        self.glide = None;
    }

    /// Where `point`, in scene units, was on the screen in the last frame,
    /// computed as `egui::Scene` does: the view scaled to fit the screen and
    /// centered on it.
    #[must_use]
    pub fn to_screen(&self, point: Pos2) -> Pos2 {
        let zoom = ZOOM.clamp(zoom_of(self.view, self.screen));
        self.screen.center() + (point - self.view.center()) * zoom
    }

    /// Glides to show the whole content.
    pub fn fit(&mut self, ui: &Ui) {
        self.go_to(ui, fitted(self.content, self.screen));
    }

    /// The current zoom; 1.0 is 100 %.
    #[must_use]
    pub fn zoom(&self) -> f32 {
        let zoom = zoom_of(self.view, self.screen);
        if zoom.is_finite() {
            zoom
        } else {
            1.0
        }
    }

    /// Where the view is going: the end of a glide, or the view itself.
    fn target(&self) -> Rect {
        self.glide.map_or(self.view, |glide| glide.to)
    }

    /// Starts gliding to `to`, or jumps there if animations are off.
    fn go_to(&mut self, ui: &Ui, to: Rect) {
        if ui.style().animation_time <= 0.0 {
            self.view = to;
            self.glide = None;
        } else {
            self.glide = Some(Glide {
                from: self.view,
                to,
                start: ui.input(|input| input.time),
            });
        }
    }

    /// Moves a glide in progress one frame on.
    fn advance(&mut self, ui: &Ui) {
        let Some(glide) = self.glide else {
            return;
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a fraction of a 0.3 s glide"
        )]
        let t = ((ui.input(|input| input.time) - glide.start) as f32 / GLIDE).clamp(0.0, 1.0);
        self.view = lerp(glide.from, glide.to, ease_out(t));
        if t < 1.0 {
            ui.ctx().request_repaint();
        } else {
            self.glide = None;
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let zoom = self.zoom();
            if ui
                .add_enabled(zoom > ZOOM.min + 1e-3, egui::Button::new("−"))
                .on_hover_text("Zoom out")
                .clicked()
            {
                self.go_to(ui, zoomed(self.view, self.screen, zoom / STEP));
            }
            if ui
                .button(format!("{:.0} %", zoom * 100.0))
                .on_hover_text("Back to 100 %")
                .clicked()
            {
                self.go_to(ui, zoomed(self.view, self.screen, 1.0));
            }
            if ui
                .add_enabled(zoom < ZOOM.max - 1e-3, egui::Button::new("+"))
                .on_hover_text("Zoom in")
                .clicked()
            {
                self.go_to(ui, zoomed(self.view, self.screen, zoom * STEP));
            }
            if ui
                .button("⛶ Fit")
                .on_hover_text("Show the whole map")
                .clicked()
            {
                self.go_to(ui, fitted(self.content, self.screen));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak("Drag to move · Ctrl+scroll or pinch to zoom");
            });
        });
    }

    /// Shows the toolbar, then the canvas in the rest of `ui`, and calls
    /// `add_contents` to draw inside it in scene units. `content` is the
    /// rectangle the content covers, used to fit it in view.
    ///
    /// The returned response is the background's: it is clicked or dragged
    /// when no node is.
    pub fn show<R>(
        &mut self,
        ui: &mut Ui,
        content: Rect,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> (Response, R) {
        let grew = content != self.content && self.content.is_positive();
        self.content = content;
        self.toolbar(ui);
        self.screen = Rect::from_min_size(ui.cursor().min, ui.available_size_before_wrap());
        if self.fit_next && self.screen.is_positive() {
            self.view = fitted(content, self.screen);
            self.fit_next = false;
        } else if grew && !self.target().contains_rect(content) {
            // New content landed out of view: glide out until it shows.
            self.go_to(ui, fitted(content, self.screen));
        }
        self.advance(ui);

        let shown = egui::Scene::new()
            .zoom_range(ZOOM)
            .show(ui, &mut self.view, |ui| {
                dots(ui);
                add_contents(ui)
            });
        if shown.response.changed() {
            // The user took over: their pan or zoom wins over a glide.
            self.glide = None;
        }
        (shown.response, shown.inner)
    }
}

/// Paints the dotted background over the part of the scene in view.
fn dots(ui: &Ui) {
    let visible = ui.clip_rect();
    if !visible.is_positive() {
        return;
    }
    let mut spacing = DOT_SPACING;
    while (visible.width() / spacing) * (visible.height() / spacing) > MAX_DOTS {
        spacing *= 2.0;
    }
    let color = ui.visuals().weak_text_color().gamma_multiply(0.35);
    let first = Pos2::new(
        (visible.min.x / spacing).floor() * spacing,
        (visible.min.y / spacing).floor() * spacing,
    );
    let mut shapes = Vec::new();
    let mut y = first.y;
    while y <= visible.max.y {
        let mut x = first.x;
        while x <= visible.max.x {
            shapes.push(Shape::circle_filled(Pos2::new(x, y), 1.0, color));
            x += spacing;
        }
        y += spacing;
    }
    ui.painter().extend(shapes);
}

/// One node's movement: from where it was drawn to where it belongs now.
#[derive(Debug, Clone, Copy)]
struct Moving {
    from: Rect,
    to: Rect,
    start: f64,
    /// A node that just appeared fades in instead of moving.
    new: bool,
}

/// Where each node is drawn, gliding to its new place when the layout
/// changes, and fading in when it is new.
///
/// The caller gives the place each node belongs in this frame, by any key;
/// [`Motion::update`] returns where to draw it and how opaque. A node that
/// is gone is forgotten at once.
#[derive(Debug)]
pub struct Motion<K> {
    nodes: HashMap<K, Moving>,
}

impl<K> Default for Motion<K> {
    fn default() -> Self {
        Motion {
            nodes: HashMap::new(),
        }
    }
}

/// Where to draw a node in this frame, and its opacity from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    /// Where the node is this frame, in scene units.
    pub rect: Rect,
    /// From 0, invisible, to 1, opaque; below 1 only while it fades in.
    pub opacity: f32,
}

impl<K: Hash + Eq + Clone> Motion<K> {
    /// Forgets every node: the next update places them all at once, as for
    /// a map that was just opened.
    pub fn reset(&mut self) {
        self.nodes.clear();
    }

    /// Where to draw each node of `targets` at time `now`, in seconds.
    /// With `animate` off, every node is at its place at once. `moving` is
    /// true while any node is still on its way, to ask for another frame.
    pub fn update(
        &mut self,
        targets: &HashMap<K, Rect>,
        now: f64,
        animate: bool,
    ) -> (HashMap<K, Drawn>, bool) {
        let first = self.nodes.is_empty();
        self.nodes.retain(|key, _| targets.contains_key(key));
        let mut frames = HashMap::with_capacity(targets.len());
        let mut moving = false;
        for (key, &target) in targets {
            let entry = self.nodes.entry(key.clone()).or_insert(Moving {
                from: target,
                to: target,
                start: now,
                new: !first,
            });
            if entry.to != target {
                let (current, _) = entry.at(now);
                *entry = Moving {
                    from: current,
                    to: target,
                    start: now,
                    new: false,
                };
            }
            if !animate {
                entry.from = target;
                entry.new = false;
            }
            let (rect, t) = entry.at(now);
            moving |= t < 1.0 && (entry.new || entry.from != entry.to);
            let opacity = if entry.new { t } else { 1.0 };
            frames.insert(key.clone(), Drawn { rect, opacity });
        }
        (frames, moving)
    }
}

impl Moving {
    /// The rectangle at `now`, and how far along the movement is, 0 to 1.
    fn at(&self, now: f64) -> (Rect, f32) {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a fraction of a 0.3 s glide"
        )]
        let t = ((now - self.start) as f32 / GLIDE).clamp(0.0, 1.0);
        let eased = ease_out(t);
        if self.new {
            // Grow from 85 % around the center while fading in.
            let scale = 0.85 + 0.15 * eased;
            (
                Rect::from_center_size(self.to.center(), self.to.size() * scale),
                t,
            )
        } else {
            (lerp(self.from, self.to, eased), t)
        }
    }
}

/// The rectangle from the origin to `size`: the bounds of content drawn from
/// the top-left corner of the scene.
#[must_use]
pub fn bounds(size: Vec2) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(size.x.max(1.0), size.y.max(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 600.0));

    #[test]
    fn a_small_map_is_fitted_at_100_percent() {
        let content = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0));
        let view = fitted(content, SCREEN);
        assert!((zoom_of(view, SCREEN) - 1.0).abs() < 1e-4);
        assert!(view.contains_rect(content));
        assert!((view.center() - content.center()).length() < 1e-3);
    }

    #[test]
    fn a_large_map_is_zoomed_out_to_fit() {
        let content = Rect::from_min_size(Pos2::ZERO, vec2(3_000.0, 400.0));
        let view = fitted(content, SCREEN);
        assert!(zoom_of(view, SCREEN) < 1.0);
        assert!(view.contains_rect(content.expand(MARGIN - 0.01)));
    }

    #[test]
    fn zoom_stays_in_range() {
        let view = zoomed(SCREEN, SCREEN, 100.0);
        assert!((zoom_of(view, SCREEN) - ZOOM.max).abs() < 1e-4);
        let view = zoomed(SCREEN, SCREEN, 0.001);
        assert!((zoom_of(view, SCREEN) - ZOOM.min).abs() < 1e-4);
        assert_eq!(view.center(), SCREEN.center());
    }

    #[test]
    fn a_glide_starts_fast_and_ends_where_it_was_going() {
        assert!(ease_out(0.0).abs() < f32::EPSILON);
        assert!((ease_out(1.0) - 1.0).abs() < f32::EPSILON);
        assert!(ease_out(0.5) > 0.5);
        let to = SCREEN.translate(vec2(100.0, 50.0));
        assert_eq!(lerp(SCREEN, to, 1.0), to);
    }

    fn targets(x: f32) -> HashMap<&'static str, Rect> {
        HashMap::from([(
            "a",
            Rect::from_min_size(Pos2::new(x, 0.0), vec2(10.0, 10.0)),
        )])
    }

    #[test]
    fn the_first_layout_is_placed_at_once() {
        let mut motion = Motion::default();
        let (frames, moving) = motion.update(&targets(0.0), 0.0, true);
        assert!(!moving);
        assert_eq!(frames["a"].rect, targets(0.0)["a"]);
        assert!((frames["a"].opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_node_glides_to_its_new_place() {
        let mut motion = Motion::default();
        motion.update(&targets(0.0), 0.0, true);
        let (frames, moving) = motion.update(&targets(100.0), 1.0, true);
        assert!(moving);
        assert!(frames["a"].rect.min.x.abs() < 1e-3, "starts where it was");
        let (frames, _) = motion.update(&targets(100.0), 1.0 + f64::from(GLIDE) / 2.0, true);
        let x = frames["a"].rect.min.x;
        assert!(x > 50.0 && x < 100.0, "past halfway, eased: {x}");
        let (frames, moving) = motion.update(&targets(100.0), 2.0, true);
        assert!(!moving);
        assert!((frames["a"].rect.min.x - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_new_node_fades_in_and_a_gone_one_is_forgotten() {
        let mut motion = Motion::default();
        motion.update(&targets(0.0), 0.0, true);
        let mut more = targets(0.0);
        more.insert(
            "b",
            Rect::from_min_size(Pos2::new(50.0, 0.0), vec2(10.0, 10.0)),
        );
        let (frames, moving) = motion.update(&more, 1.0, true);
        assert!(moving);
        assert!(frames["b"].opacity < 0.01);
        assert!(frames["b"].rect.width() < 10.0);
        let (frames, _) = motion.update(&more, 2.0, true);
        assert!((frames["b"].opacity - 1.0).abs() < f32::EPSILON);
        let (frames, _) = motion.update(&targets(0.0), 3.0, true);
        assert!(!frames.contains_key("b"));
        assert_eq!(motion.nodes.len(), 1);
    }

    #[test]
    fn without_animations_everything_is_in_place_at_once() {
        let mut motion = Motion::default();
        motion.update(&targets(0.0), 0.0, false);
        let mut more = targets(100.0);
        more.insert(
            "b",
            Rect::from_min_size(Pos2::new(50.0, 0.0), vec2(10.0, 10.0)),
        );
        let (frames, moving) = motion.update(&more, 0.1, false);
        assert!(!moving);
        assert_eq!(frames["a"].rect, more["a"]);
        assert!((frames["b"].opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_canvas_runs_without_a_window() {
        let context = egui::Context::default();
        let mut canvas = Canvas::default();
        for _ in 0..2 {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                let (_, drawn) = canvas.show(ui, bounds(vec2(300.0, 200.0)), |_| 7);
                assert_eq!(drawn, 7);
            });
            output.textures_delta.clear();
        }
        assert!(!canvas.fit_next);
        assert!((canvas.zoom() - 1.0).abs() < 1e-4);
    }
}
