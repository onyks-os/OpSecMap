// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window's panels: the warning, the tables and forms that edit the map,
//! the scenario, and the result as text.
//!
//! This is the textual view the architecture requires (section 9): every fact
//! the graph shows is here too, reachable with Tab and readable by a screen
//! reader through AccessKit. Statuses always have an icon and a text, never a
//! color alone.

use eframe::egui::{self, RichText, Ui};
use opsecmap::{DocumentationCoverage, ResourceId, ResourceStatus, RouteId};

use crate::editor::{Editor, Role};
use crate::graph::GraphView;
use crate::theme::{self, Tone};

/// What the user is typing in the forms, kept between frames.
#[derive(Debug, Default)]
pub struct Forms {
    resource_id: String,
    resource_label: String,
    route_id: String,
    route_label: String,
    route_target: Option<ResourceId>,
    route_prerequisites: Vec<ResourceId>,
}

/// An action chosen while the map is borrowed for drawing, applied after.
enum Action {
    Coverage(ResourceId, DocumentationCoverage),
    Role(ResourceId, Role),
    RemoveResource(ResourceId),
    RemoveRoute(RouteId),
}

/// For a status: an icon, a text, and a tone whose color is never the only
/// clue.
#[must_use]
pub fn describe(status: &ResourceStatus<'_>) -> (&'static str, String, Tone) {
    match status {
        ResourceStatus::Excluded => ("✖", "excluded by the scenario".to_string(), Tone::Bad),
        ResourceStatus::AvailableAtStart => ("🔑", "available at start".to_string(), Tone::Good),
        ResourceStatus::AccessibleVia(route) => (
            "✔",
            format!("accessible via {}", route.as_str()),
            Tone::Good,
        ),
        ResourceStatus::NotAccessible => (
            "⛔",
            "not accessible with the documented procedures".to_string(),
            Tone::Bad,
        ),
        ResourceStatus::Undetermined => (
            "?",
            "undetermined: documentation incomplete or not declared".to_string(),
            Tone::Warning,
        ),
    }
}

pub fn coverage_name(coverage: DocumentationCoverage) -> &'static str {
    match coverage {
        DocumentationCoverage::Unknown => "unknown",
        DocumentationCoverage::Incomplete => "incomplete",
        DocumentationCoverage::Complete => "complete",
    }
}

pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::NotAssumed => "not assumed",
        Role::Initial => "available at start",
        Role::Excluded => "lost",
    }
}

/// Draws the whole window.
pub fn show(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms, graph: &mut GraphView) {
    egui::Panel::top("warning").show(ui, |ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "⚠ The encryption has not been independently reviewed yet: use fictional maps.",
            )
            .strong(),
        );
        if let Some(error) = editor.error() {
            ui.colored_label(theme::tone(ui.visuals(), Tone::Bad), format!("✖ {error}"));
        }
        ui.add_space(4.0);
    });

    egui::Panel::left("tables")
        .resizable(true)
        .default_size(460.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut actions = Vec::new();
                resources(ui, editor, &mut actions);
                add_resource(ui, editor, forms);
                ui.separator();
                routes(ui, editor, &mut actions);
                add_route(ui, editor, forms);
                ui.separator();
                scenario(ui, editor, &mut actions);
                ui.separator();
                result(ui, editor);
                apply(editor, forms, actions);
            });
        });

    let canvas = egui::Frame::central_panel(ui.style()).fill(theme::canvas(ui.visuals()));
    egui::CentralPanel::default().frame(canvas).show(ui, |ui| {
        if editor.map().is_empty() {
            ui.heading("Graph");
            ui.label("Add a resource on the left, or open a map from the File menu.");
            return;
        }
        ui.label(
            "Click a resource to change its role. Double-click the background to add a \
             resource; drag from one resource to another to connect them; right-click for \
             more. A dashed arrow closes a cycle and points back up.",
        );
        graph.show(ui, editor);
    });
}

fn apply(editor: &mut Editor, forms: &mut Forms, actions: Vec<Action>) {
    for action in actions {
        // A refused action keeps its message in the editor, shown at the top.
        let _ = match action {
            Action::Coverage(id, coverage) => editor.set_coverage(&id, coverage),
            Action::Role(id, role) => {
                editor.set_role(&id, role);
                Ok(())
            }
            Action::RemoveResource(id) => {
                let removed = editor.remove_resource(&id);
                if removed.is_ok() {
                    forms.route_prerequisites.retain(|p| *p != id);
                    if forms.route_target.as_ref() == Some(&id) {
                        forms.route_target = None;
                    }
                }
                removed
            }
            Action::RemoveRoute(id) => editor.remove_route(&id),
        };
    }
}

fn resources(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    ui.heading("Resources");
    if editor.map().resources().is_empty() {
        ui.label("No resources yet.");
        return;
    }
    egui::Grid::new("resources")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            ui.strong("ID");
            ui.strong("Label");
            ui.strong("Documentation");
            ui.label("");
            ui.end_row();
            for resource in editor.map().resources() {
                let id = resource.id();
                ui.monospace(id.as_str());
                ui.label(resource.label());
                let mut coverage = resource.coverage();
                egui::ComboBox::from_id_salt(("coverage", id.as_str()))
                    .selected_text(coverage_name(coverage))
                    .show_ui(ui, |ui| {
                        for option in [
                            DocumentationCoverage::Unknown,
                            DocumentationCoverage::Incomplete,
                            DocumentationCoverage::Complete,
                        ] {
                            ui.selectable_value(&mut coverage, option, coverage_name(option));
                        }
                    });
                if coverage != resource.coverage() {
                    actions.push(Action::Coverage(id.clone(), coverage));
                }
                if ui
                    .button("Remove")
                    .on_hover_text(format!("Remove resource {}", id.as_str()))
                    .clicked()
                {
                    actions.push(Action::RemoveResource(id.clone()));
                }
                ui.end_row();
            }
        });
}

/// A text field with a visible label that screen readers announce with it.
fn field(ui: &mut Ui, label: &str, text: &mut String) {
    let label = ui.label(label);
    ui.add(egui::TextEdit::singleline(text).desired_width(140.0))
        .labelled_by(label.id);
}

fn add_resource(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) {
    ui.horizontal_wrapped(|ui| {
        field(ui, "ID", &mut forms.resource_id);
        field(ui, "Label", &mut forms.resource_label);
        if ui.button("Add resource").clicked()
            && editor
                .add_resource(forms.resource_id.trim(), &forms.resource_label)
                .is_ok()
        {
            forms.resource_id.clear();
            forms.resource_label.clear();
        }
    });
}

fn routes(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    ui.heading("Routes");
    ui.label("A route needs all its prerequisites; any one route to a resource is enough.");
    if editor.map().routes().is_empty() {
        ui.label("No routes yet.");
        return;
    }
    egui::Grid::new("routes")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            ui.strong("ID");
            ui.strong("Reaches");
            ui.strong("Needs all of");
            ui.label("");
            ui.end_row();
            for route in editor.map().routes() {
                ui.monospace(route.id().as_str())
                    .on_hover_text(route.label());
                ui.monospace(route.target().as_str());
                let needs: Vec<&str> = route
                    .prerequisites()
                    .iter()
                    .map(ResourceId::as_str)
                    .collect();
                ui.label(needs.join(" + "));
                if ui
                    .button("Remove")
                    .on_hover_text(format!("Remove route {}", route.id().as_str()))
                    .clicked()
                {
                    actions.push(Action::RemoveRoute(route.id().clone()));
                }
                ui.end_row();
            }
        });
}

fn add_route(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) {
    if editor.map().resources().is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        field(ui, "ID", &mut forms.route_id);
        field(ui, "Label", &mut forms.route_label);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Reaches");
        egui::ComboBox::from_id_salt("route target")
            .selected_text(
                forms
                    .route_target
                    .as_ref()
                    .map_or("choose…", ResourceId::as_str),
            )
            .show_ui(ui, |ui| {
                for resource in editor.map().resources() {
                    ui.selectable_value(
                        &mut forms.route_target,
                        Some(resource.id().clone()),
                        resource.id().as_str(),
                    );
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Needs all of");
        for resource in editor.map().resources() {
            let id = resource.id();
            let mut checked = forms.route_prerequisites.contains(id);
            if ui.checkbox(&mut checked, id.as_str()).changed() {
                if checked {
                    forms.route_prerequisites.push(id.clone());
                } else {
                    forms.route_prerequisites.retain(|p| p != id);
                }
            }
        }
    });
    if ui.button("Add route").clicked() {
        let target = forms
            .route_target
            .as_ref()
            .map_or("", ResourceId::as_str)
            .to_string();
        // Prerequisites in map order, whatever order they were ticked in.
        let prerequisites: Vec<ResourceId> = editor
            .map()
            .resources()
            .iter()
            .map(|r| r.id().clone())
            .filter(|id| forms.route_prerequisites.contains(id))
            .collect();
        if editor
            .add_route(
                forms.route_id.trim(),
                &target,
                &prerequisites,
                &forms.route_label,
            )
            .is_ok()
        {
            *forms = Forms {
                resource_id: std::mem::take(&mut forms.resource_id),
                resource_label: std::mem::take(&mut forms.resource_label),
                ..Forms::default()
            };
        }
    }
}

fn scenario(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    if editor.map().resources().is_empty() {
        return;
    }
    ui.heading("Scenario");
    ui.label(
        "What you have at the start, and what you have lost. The rest follows from the routes.",
    );
    egui::Grid::new("scenario").num_columns(2).show(ui, |ui| {
        for resource in editor.map().resources() {
            let id = resource.id();
            let current = editor.role(id);
            let mut role = current;
            let label = ui.monospace(id.as_str());
            egui::ComboBox::from_id_salt(("role", id.as_str()))
                .selected_text(role_name(role))
                .show_ui(ui, |ui| {
                    for option in [Role::NotAssumed, Role::Initial, Role::Excluded] {
                        ui.selectable_value(&mut role, option, role_name(option));
                    }
                })
                .response
                .labelled_by(label.id);
            if role != current {
                actions.push(Action::Role(id.clone(), role));
            }
            ui.end_row();
        }
    });
}

fn result(ui: &mut Ui, editor: &Editor) {
    if editor.map().resources().is_empty() {
        return;
    }
    ui.heading("Result");
    for resource in editor.map().resources() {
        let (icon, text, tone) = describe(&editor.status(resource.id()));
        let color = theme::tone(ui.visuals(), tone);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(color, RichText::new(icon).strong());
            ui.monospace(resource.id().as_str());
            ui.label(text);
        });
    }
    let Some(evaluation) = editor.evaluation() else {
        return;
    };
    ui.label(RichText::new("Blocked routes").strong());
    if evaluation.blocked_routes().is_empty() {
        ui.label("None.");
    }
    for blocked in evaluation.blocked_routes() {
        let missing: Vec<&str> = blocked.missing().iter().map(ResourceId::as_str).collect();
        ui.label(format!(
            "{} to {}: missing {}",
            blocked.route().as_str(),
            blocked.target().as_str(),
            missing.join(", ")
        ));
    }
}

#[cfg(test)]
mod tests {
    use opsecmap::{ResourceStatus, RouteId};

    use super::describe;

    #[test]
    fn every_status_has_an_icon_and_a_text() {
        let route = RouteId::new("test-route".to_string()).unwrap_or_else(|_| unreachable!());
        let all = [
            ResourceStatus::Excluded,
            ResourceStatus::AvailableAtStart,
            ResourceStatus::AccessibleVia(&route),
            ResourceStatus::NotAccessible,
            ResourceStatus::Undetermined,
        ];
        let mut icons = Vec::new();
        for status in &all {
            let (icon, text, _) = describe(status);
            assert!(!icon.is_empty() && !text.is_empty());
            icons.push(icon);
        }
        assert!(describe(&all[2]).1.ends_with("test-route"));
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), all.len(), "each status has its own icon");
    }

    /// The icons must exist in the fonts the app ships: a missing glyph is
    /// drawn as an empty box, and the status would be told by color alone.
    #[test]
    fn every_icon_has_a_glyph() {
        let context = eframe::egui::Context::default();
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let route = RouteId::new("test-route".to_string()).unwrap_or_else(|_| unreachable!());
        let statuses = [
            ResourceStatus::Excluded,
            ResourceStatus::AvailableAtStart,
            ResourceStatus::AccessibleVia(&route),
            ResourceStatus::NotAccessible,
            ResourceStatus::Undetermined,
        ];
        let font = eframe::egui::FontId::proportional(13.0);
        context.fonts_mut(|fonts| {
            for status in &statuses {
                let icon = describe(status).0;
                assert!(fonts.has_glyphs(&font, icon), "no glyph for {icon}");
            }
            for other in ["⚠", "⛶", "−", "•"] {
                assert!(fonts.has_glyphs(&font, other), "no glyph for {other}");
            }
        });
    }
}
