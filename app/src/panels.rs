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
use opsecmap::{DocumentationCoverage, ResourceId, ResourceStatus, RouteId, Suggestion};

use crate::editor::{Editor, Role};
use crate::graph::{self, GraphView};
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
    group_name: String,
    group_members: Vec<ResourceId>,
}

/// An action chosen while the map is borrowed for drawing, applied after.
enum Action {
    Coverage(ResourceId, DocumentationCoverage),
    Role(ResourceId, Role),
    Roles(Vec<ResourceId>, Role),
    RemoveResource(ResourceId),
    RemoveRoute(RouteId),
    RemoveGroup(String),
}

/// For a status: an icon, a text, and a tone whose color is never the only
/// clue. `editor` gives the name of the route a status names.
#[must_use]
pub fn describe(status: &ResourceStatus<'_>, editor: &Editor) -> (&'static str, String, Tone) {
    match status {
        ResourceStatus::Excluded => ("✖", "excluded by the scenario".to_string(), Tone::Bad),
        ResourceStatus::AvailableAtStart => ("🔑", "available at start".to_string(), Tone::Good),
        ResourceStatus::AccessibleVia(route) => (
            "✔",
            format!("accessible via {}", editor.route_label_of(route)),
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

/// Shows the side panel, or reduces it to a strip.
pub const TOGGLE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::B);

/// Draws the whole window. `reduced` is whether the side panel is a strip.
pub fn show(
    ui: &mut Ui,
    editor: &mut Editor,
    forms: &mut Forms,
    graph: &mut GraphView,
    reduced: &mut bool,
) {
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

    if ui.input_mut(|i| i.consume_shortcut(&TOGGLE)) {
        *reduced = !*reduced;
    }
    let mut open = !*reduced;
    let mut pressed = false;
    egui::Panel::show_switched(
        ui,
        &mut open,
        egui::Panel::left("strip")
            .resizable(false)
            .exact_size(STRIP),
        egui::Panel::left("tables")
            .resizable(true)
            .default_size(460.0),
        |ui, open| {
            if open {
                pressed = side(ui, editor, forms);
            } else {
                pressed = strip(ui, editor);
            }
        },
    );
    // Dragging the edge past the strip changes `open` too.
    *reduced = open == pressed;

    let canvas = egui::Frame::central_panel(ui.style()).fill(theme::canvas(ui.visuals()));
    egui::CentralPanel::default().frame(canvas).show(ui, |ui| {
        if !editor.map().is_empty() {
            ui.label(
                "Click a resource to change its role. Double-click the background to add a \
                 resource; drag from one resource to another to connect them; right-click for \
                 more. A dashed arrow closes a cycle and points back up.",
            );
        }
        graph.show(ui, editor);
    });
}

/// The width of the reduced side panel, margins included.
const STRIP: f32 = 44.0;

/// The button that reduces the side panel or brings it back.
fn toggle(ui: &mut Ui, icon: &str, action: &str) -> bool {
    let button = ui.button(icon);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, action));
    let keys = ui.ctx().format_shortcut(&TOGGLE);
    button.on_hover_text(format!("{action} ({keys})")).clicked()
}

/// The reduced side panel: the button to bring it back, and a sign if it
/// hides a warning. Returns whether the button was pressed.
fn strip(ui: &mut Ui, editor: &Editor) -> bool {
    ui.vertical_centered(|ui| {
        ui.add_space(4.0);
        let pressed = toggle(ui, "⏵", "Show the side panel");
        if !editor.circular().is_empty() {
            ui.add_space(8.0);
            let warning = theme::tone(ui.visuals(), Tone::Warning);
            ui.colored_label(warning, RichText::new("⚠").strong())
                .on_hover_ui(|ui| circles(ui, editor));
        }
        pressed
    })
    .inner
}

/// The side panel: everything the graph shows, as text and forms. Returns
/// whether the button to reduce it was pressed.
fn side(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) -> bool {
    ui.add_space(4.0);
    let pressed = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            toggle(ui, "⏴", "Reduce the side panel")
        })
        .inner;
    // Rows fit the panel's width: names are cut or wrapped, never the
    // buttons after them.
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut actions = Vec::new();
            // The answers first: below the lists nobody would find them.
            if !editor.map().is_empty() {
                scenario(ui, editor, &mut actions);
                ui.separator();
                to_do(ui, editor);
                ui.separator();
                result(ui, editor);
                ui.separator();
            }
            resources(ui, editor, &mut actions);
            add_resource(ui, editor, forms);
            ui.separator();
            routes(ui, editor, &mut actions);
            add_route(ui, editor, forms);
            if !editor.map().is_empty() {
                ui.separator();
                groups(ui, editor, &mut actions);
                add_group(ui, editor, forms);
            }
            apply(editor, forms, actions);
        });
    pressed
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
            Action::Roles(ids, role) => {
                editor.set_roles(&ids, role);
                Ok(())
            }
            Action::RemoveResource(id) => {
                let removed = editor.remove_resource(&id);
                if removed.is_ok() {
                    forms.route_prerequisites.retain(|p| *p != id);
                    forms.group_members.retain(|p| *p != id);
                    if forms.route_target.as_ref() == Some(&id) {
                        forms.route_target = None;
                    }
                }
                removed
            }
            Action::RemoveRoute(id) => editor.remove_route(&id),
            Action::RemoveGroup(name) => editor.remove_group(&name),
        };
    }
}

/// One row of a list: `name`, cut if it does not fit, with `id` on hover,
/// then `controls` in the `width` left for them. Every other row is shaded.
fn list_row(
    ui: &mut Ui,
    index: usize,
    name: &str,
    id: &str,
    width: f32,
    controls: impl FnOnce(&mut Ui, &egui::Response),
) {
    let fill = if index.is_multiple_of(2) {
        ui.visuals().faint_bg_color
    } else {
        egui::Color32::TRANSPARENT
    };
    let frame = egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::vec2(4.0, 2.0));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            let room = (ui.available_width() - width - spacing).max(60.0);
            let size = egui::vec2(room, ui.spacing().interact_size.y);
            let left = egui::Layout::left_to_right(egui::Align::Center);
            let label = ui
                .allocate_ui_with_layout(size, left, |ui| {
                    ui.set_min_width(room);
                    ui.add(egui::Label::new(name).truncate()).on_hover_text(id)
                })
                .inner;
            controls(ui, &label);
        });
    });
}

fn resources(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    ui.heading("Resources");
    if editor.map().resources().is_empty() {
        ui.label("No resources yet.");
        return;
    }
    ui.label("For each, whether you wrote down every way in.");
    for (index, resource) in editor.map().resources().iter().enumerate() {
        let id = resource.id();
        list_row(
            ui,
            index,
            resource.label(),
            id.as_str(),
            198.0,
            |ui, label| {
                let mut coverage = resource.coverage();
                egui::ComboBox::from_id_salt(("coverage", id.as_str()))
                    .width(110.0)
                    .selected_text(coverage_name(coverage))
                    .show_ui(ui, |ui| {
                        for option in [
                            DocumentationCoverage::Unknown,
                            DocumentationCoverage::Incomplete,
                            DocumentationCoverage::Complete,
                        ] {
                            ui.selectable_value(&mut coverage, option, coverage_name(option));
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if coverage != resource.coverage() {
                    actions.push(Action::Coverage(id.clone(), coverage));
                }
                if ui
                    .button("Remove")
                    .on_hover_text(format!("Remove resource {}", resource.label()))
                    .clicked()
                {
                    actions.push(Action::RemoveResource(id.clone()));
                }
            },
        );
    }
}

/// A text field with a visible label that screen readers announce with it.
/// `hint` shows in grey while it is empty.
fn field(ui: &mut Ui, label: &str, text: &mut String, hint: &str) {
    let label = ui.label(label);
    let edit = ui
        .add(
            egui::TextEdit::singleline(text)
                .desired_width(140.0)
                .hint_text(hint),
        )
        .labelled_by(label.id);
    // The field is narrow: the whole hint shows on hover.
    if text.is_empty() && !hint.is_empty() {
        edit.on_hover_text(hint);
    }
}

/// The grey hint of an optional ID field: the ID it will get if left blank.
fn automatic(id: &str) -> String {
    format!("automatic: {id}")
}

fn add_resource(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) {
    ui.horizontal_wrapped(|ui| {
        field(ui, "Name", &mut forms.resource_label, "e.g. Test phone");
        let hint = if forms.resource_label.trim().is_empty() {
            "optional".to_string()
        } else {
            automatic(&editor.resource_id_for(forms.resource_label.trim()))
        };
        field(ui, "ID", &mut forms.resource_id, &hint);
        if ui.button("Add resource").clicked()
            && editor
                .add_named_resource(&forms.resource_id, &forms.resource_label)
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
    for (index, route) in editor.map().routes().iter().enumerate() {
        let id = route.id();
        list_row(ui, index, route.label(), id.as_str(), 80.0, |ui, _| {
            if ui
                .button("Remove")
                .on_hover_text(format!("Remove route {}", route.label()))
                .clicked()
            {
                actions.push(Action::RemoveRoute(id.clone()));
            }
        });
        ui.indent(("route", id.as_str()), |ui| {
            ui.weak(format!(
                "reaches {}, needs {}",
                editor.label_of(route.target()),
                route
                    .prerequisites()
                    .iter()
                    .map(|id| editor.label_of(id))
                    .collect::<Vec<_>>()
                    .join(" + ")
            ));
        });
    }
}

fn add_route(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) {
    if editor.map().resources().is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Reaches");
        let chosen = forms
            .route_target
            .as_ref()
            .map_or("choose…", |id| editor.label_of(id))
            .to_string();
        egui::ComboBox::from_id_salt("route target")
            .selected_text(chosen)
            .show_ui(ui, |ui| {
                for resource in editor.map().resources() {
                    ui.selectable_value(
                        &mut forms.route_target,
                        Some(resource.id().clone()),
                        editor.label_of(resource.id()),
                    )
                    .on_hover_text(resource.id().as_str());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Needs all of");
        tick(ui, editor, &mut forms.route_prerequisites);
    });
    let prerequisites = in_map_order(editor, &forms.route_prerequisites);
    let label = match (&forms.route_target, forms.route_label.trim()) {
        (Some(target), "") if !prerequisites.is_empty() => {
            editor.route_label_for(target, &prerequisites)
        }
        (_, typed) => typed.to_string(),
    };
    ui.horizontal_wrapped(|ui| {
        let name_hint = if forms.route_label.trim().is_empty() && !label.is_empty() {
            automatic(&label)
        } else {
            "optional".to_string()
        };
        field(ui, "Name", &mut forms.route_label, &name_hint);
        let id_hint = if label.is_empty() {
            "optional".to_string()
        } else {
            automatic(&editor.route_id_for(&label))
        };
        field(ui, "ID", &mut forms.route_id, &id_hint);
    });
    if ui.button("Add route").clicked()
        && editor
            .add_named_route(
                &forms.route_id,
                &forms.route_label,
                forms.route_target.as_ref(),
                &prerequisites,
            )
            .is_ok()
    {
        *forms = Forms {
            resource_id: std::mem::take(&mut forms.resource_id),
            resource_label: std::mem::take(&mut forms.resource_label),
            group_name: std::mem::take(&mut forms.group_name),
            group_members: std::mem::take(&mut forms.group_members),
            ..Forms::default()
        };
    }
}

/// A box to tick for every resource; `chosen` are the ticked ones.
fn tick(ui: &mut Ui, editor: &Editor, chosen: &mut Vec<ResourceId>) {
    for resource in editor.map().resources() {
        let id = resource.id();
        let mut checked = chosen.contains(id);
        if ui
            .checkbox(&mut checked, resource.label())
            .on_hover_text(id.as_str())
            .changed()
        {
            if checked {
                chosen.push(id.clone());
            } else {
                chosen.retain(|p| p != id);
            }
        }
    }
}

/// `chosen` in map order, whatever order they were ticked in.
fn in_map_order(editor: &Editor, chosen: &[ResourceId]) -> Vec<ResourceId> {
    let ids = editor.map().resources().iter().map(|r| r.id().clone());
    ids.filter(|id| chosen.contains(id)).collect()
}

/// What is kept together: one theft or fire takes all of it.
fn groups(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    ui.heading("Kept together");
    ui.label("Things in one bag or one drawer, which a theft or a fire takes at once.");
    for (index, group) in editor.map().groups().iter().enumerate() {
        let members = editor.labels_of(group.members());
        list_row(ui, index, group.name(), &members, 80.0, |ui, _| {
            if ui
                .button("Remove")
                .on_hover_text(format!("Remove {}; what is in it stays", group.name()))
                .clicked()
            {
                actions.push(Action::RemoveGroup(group.name().to_string()));
            }
        });
        ui.indent(("group", group.name()), |ui| ui.weak(members));
    }
}

fn add_group(ui: &mut Ui, editor: &mut Editor, forms: &mut Forms) {
    ui.horizontal_wrapped(|ui| {
        field(ui, "Name", &mut forms.group_name, "e.g. Test bag");
        tick(ui, editor, &mut forms.group_members);
    });
    if ui.button("Add group").clicked() {
        let members = in_map_order(editor, &forms.group_members);
        if editor.add_group(&forms.group_name, &members).is_ok() {
            forms.group_name.clear();
            forms.group_members.clear();
        }
    }
}

fn scenario(ui: &mut Ui, editor: &Editor, actions: &mut Vec<Action>) {
    ui.heading("Scenario");
    ui.label(
        "What you have at the start, and what you have lost. The rest follows from the routes.",
    );
    for (index, resource) in editor.map().resources().iter().enumerate() {
        let id = resource.id();
        list_row(
            ui,
            index,
            resource.label(),
            id.as_str(),
            150.0,
            |ui, label| {
                let current = editor.role(id);
                let mut role = current;
                egui::ComboBox::from_id_salt(("role", id.as_str()))
                    .width(140.0)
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
            },
        );
    }
    for (index, group) in editor.map().groups().iter().enumerate() {
        let members = group.members();
        let index = editor.map().resources().len() + index;
        let name = format!("{} (all of it)", group.name());
        let hover = editor.labels_of(members);
        list_row(ui, index, &name, &hover, 150.0, |ui, _| {
            let lost = members.iter().all(|id| editor.role(id) == Role::Excluded);
            let (text, role) = if lost {
                ("Have it again", Role::Initial)
            } else {
                ("Lose it all", Role::Excluded)
            };
            if ui.button(text).on_hover_text(hover.as_str()).clicked() {
                actions.push(Action::Roles(members.to_vec(), role));
            }
        });
    }
}

/// How many things to do are shown before the rest folds.
const TO_DO_SHOWN: usize = 5;

/// The checklist: what to add so that one loss does not lock anyone out, in
/// words that need no knowledge of routes or graphs.
fn to_do(ui: &mut Ui, editor: &Editor) {
    ui.heading("What to do");
    let to_do = editor.suggestions();
    if to_do.is_empty() {
        ui.label(if editor.losses().is_empty() {
            "Mark what you have in the scenario above, and this list says what to add."
        } else {
            "Nothing: on this map, losing any one thing leaves you a way into everything."
        });
        return;
    }
    ui.label(
        "For example printed backup codes, a second security key, or a second device at home.",
    );
    let (first, rest) = to_do.split_at(to_do.len().min(TO_DO_SHOWN));
    for suggestion in first {
        item(ui, editor, suggestion);
    }
    if !rest.is_empty() {
        ui.collapsing(format!("{} more", rest.len()), |ui| {
            for suggestion in rest {
                item(ui, editor, suggestion);
            }
        });
    }
}

/// One line of the checklist.
fn item(ui: &mut Ui, editor: &Editor, suggestion: &Suggestion) {
    let (what, why) = advice(editor, suggestion);
    ui.horizontal_wrapped(|ui| {
        ui.label("☐");
        ui.strong(what);
        ui.label(why);
    });
}

/// A suggestion in plain words: what to add, and why. "Locked out" is only for
/// resources whose documentation is complete, as in the result: for the others
/// a way in may just not be written down.
fn advice(editor: &Editor, suggestion: &Suggestion) -> (String, String) {
    let complete = |id: &ResourceId| {
        let resource = editor.map().find(id);
        resource.is_some_and(|r| r.coverage() == DocumentationCoverage::Complete)
    };
    match suggestion {
        Suggestion::AddWay { resource, opens } => {
            let mut why = if complete(resource) {
                "You are locked out of it now.".to_string()
            } else {
                "No way in that you wrote down works now: check if you forgot one.".to_string()
            };
            if !opens.is_empty() {
                why.push_str(" It would also bring back ");
                why.push_str(&editor.labels_of(opens));
                why.push('.');
            }
            let what = format!("Add another way into {}.", editor.label_of(resource));
            (what, why)
        }
        Suggestion::BreakCircle { resource, through } => {
            let (through, resource) = (editor.labels_of(through), editor.label_of(resource));
            (
                format!("Add a way into {through} that does not need {resource}."),
                format!("Lose {resource}, and each waits for the other."),
            )
        }
        Suggestion::AddSpare {
            resource,
            losing,
            groups,
        } => {
            let mut causes: Vec<String> = losing
                .iter()
                .map(|id| editor.label_of(id).to_string())
                .collect();
            causes.extend(groups.iter().map(|name| format!("all of {name}")));
            let what = format!("Add a second way into {}.", editor.label_of(resource));
            let effect = if complete(resource) {
                "locks you out"
            } else {
                "closes every way in you wrote down"
            };
            let why = match causes.as_slice() {
                [one] => format!("Losing {one} {effect}."),
                _ => format!("Losing any one of these {effect}: {}.", causes.join(", ")),
            };
            (what, why)
        }
    }
}

fn result(ui: &mut Ui, editor: &Editor) {
    ui.heading("Result");
    for resource in editor.map().resources() {
        let (icon, text, tone) = describe(&editor.status(resource.id()), editor);
        let color = theme::tone(ui.visuals(), tone);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(color, RichText::new(icon).strong());
            ui.strong(resource.label())
                .on_hover_text(resource.id().as_str());
            ui.label(text);
        });
    }
    circles(ui, editor);
    losses(ui, editor);
    let Some(evaluation) = editor.evaluation() else {
        return;
    };
    ui.label(RichText::new("Blocked routes").strong());
    if evaluation.blocked_routes().is_empty() {
        ui.label("None.");
    }
    for blocked in evaluation.blocked_routes() {
        ui.label(format!(
            "{} to {}: missing {}",
            editor.route_label_of(blocked.route()),
            editor.label_of(blocked.target()),
            editor.labels_of(blocked.missing())
        ))
        .on_hover_text(blocked.route().as_str());
    }
}

/// The routes that go in a circle: nothing shows them while all works.
fn circles(ui: &mut Ui, editor: &Editor) {
    let warning = theme::tone(ui.visuals(), Tone::Warning);
    for found in editor.circular() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(warning, RichText::new("⚠").strong());
            ui.strong(editor.route_label_of(found.route()))
                .on_hover_text(found.route().as_str());
            ui.label(graph::circle(editor, found));
        });
    }
}

/// What losing one more thing would cost, the worst first.
fn losses(ui: &mut Ui, editor: &Editor) {
    if editor.losses().is_empty() && editor.group_losses().is_empty() {
        return;
    }
    ui.label(RichText::new("If you lost one more thing").strong());
    let groups = editor.map().groups().iter();
    let mut losses: Vec<(String, String, &[ResourceId])> = editor
        .group_losses()
        .iter()
        .map(|(name, lost)| {
            let group = groups.clone().find(|group| group.name() == name);
            let members = group.map_or(String::new(), |group| editor.labels_of(group.members()));
            (format!("{name} (all of it)"), members, lost.as_slice())
        })
        .collect();
    losses.extend(editor.losses().iter().map(|(id, lost)| {
        let (name, id) = (editor.label_of(id), id.as_str());
        (name.to_string(), id.to_string(), lost.as_slice())
    }));
    losses.sort_by_key(|(_, _, lost)| std::cmp::Reverse(lost.len()));
    let (costly, free): (Vec<_>, Vec<_>) = losses.into_iter().partition(|(_, _, l)| !l.is_empty());
    for (name, hover, lost) in costly {
        ui.horizontal_wrapped(|ui| {
            ui.strong(name).on_hover_text(hover);
            ui.label(format!("you also lose {}", editor.labels_of(lost)));
        });
    }
    if !free.is_empty() {
        let names: Vec<String> = free.into_iter().map(|(name, _, _)| name).collect();
        ui.label(format!("Nothing else for: {}.", names.join(", ")));
    }
}

#[cfg(test)]
mod tests {
    use opsecmap::{DocumentationCoverage, ResourceId, ResourceStatus, RouteId};

    use super::describe;
    use crate::editor::Editor;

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
            let (icon, text, _) = describe(status, &Editor::default());
            assert!(!icon.is_empty() && !text.is_empty());
            icons.push(icon);
        }
        assert!(describe(&all[2], &Editor::default())
            .1
            .ends_with("test-route"));
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), all.len(), "each status has its own icon");
    }

    #[test]
    fn ctrl_b_and_the_button_reduce_the_side_panel_and_bring_it_back() {
        use eframe::egui::{self, vec2, Event, Pos2, Rect};
        let context = egui::Context::default();
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let (mut editor, mut forms) = (Editor::default(), super::Forms::default());
        let (mut graph, mut reduced) = (super::GraphView::default(), false);
        let mut frame = |events: Vec<Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 700.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                super::show(ui, &mut editor, &mut forms, &mut graph, &mut reduced);
            });
            output.textures_delta.clear();
            reduced
        };
        let ctrl_b = || Event::Key {
            key: egui::Key::B,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        for _ in 0..3 {
            assert!(!frame(vec![]), "open at first");
        }
        assert!(frame(vec![ctrl_b()]), "reduced");
        assert!(frame(vec![]), "and it stays so");

        // The button is in the middle of the strip, under the warning.
        let at = Pos2::new(super::STRIP / 2.0, 50.0);
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(at)]);
        frame(vec![button(true)]);
        assert!(!frame(vec![button(false)]), "the button brings it back");
        assert!(!frame(vec![]), "and it stays so");
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn a_whole_map_uses_the_space_of_the_reduced_panel_and_a_zoomed_one_stays() {
        use eframe::egui::{self, vec2, Event, Pos2, Rect};
        let context = egui::Context::default();
        let mut editor = Editor::default();
        for name in ["email", "bank"] {
            let template = crate::templates::find(name).expect("exists");
            editor.apply_template(template).expect("fits");
        }
        let (mut forms, mut graph) = (super::Forms::default(), super::GraphView::default());
        let mut time = 0.0;
        // The zoom once the panel has stopped moving.
        let mut zoom = |mut reduced: bool, first: Vec<Event>| {
            let mut events = Some(first);
            for _ in 0..30 {
                time += 0.04;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 1200.0))),
                    time: Some(time),
                    events: events.take().unwrap_or_default(),
                    ..egui::RawInput::default()
                };
                let mut output = context.run_ui(input, |ui| {
                    super::show(ui, &mut editor, &mut forms, &mut graph, &mut reduced);
                });
                output.textures_delta.clear();
            }
            graph.zoom()
        };
        let same = |a: f32, b: f32| (a - b).abs() < 0.01;

        let open = zoom(false, vec![]);
        let reduced = zoom(true, vec![]);
        assert!(reduced > open * 1.2, "larger: {open} then {reduced}");
        assert!(same(zoom(false, vec![]), open), "and back");
        assert!(same(zoom(true, vec![]), reduced), "every time");

        zoom(true, vec![Event::PointerMoved(Pos2::new(800.0, 400.0))]);
        let chosen = zoom(true, vec![Event::Zoom(1.5)]);
        assert!(chosen > reduced * 1.2, "zoomed in: {chosen}");
        zoom(false, vec![]);
        assert!(same(zoom(true, vec![]), chosen), "the user's zoom is kept");
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn the_checklist_names_what_to_add_and_why() {
        let lines = |editor: &Editor| -> Vec<String> {
            let to_do = editor.suggestions().iter();
            to_do
                .map(|s| super::advice(editor, s))
                .map(|(what, why)| format!("{what} {why}"))
                .collect()
        };
        let mut editor = Editor::default();
        assert_eq!(lines(&editor), Vec::<String>::new());
        editor.open_example(&crate::examples::EXAMPLES[0]);
        assert!(lines(&editor).contains(
            &"Add a second way into Email account. Losing Phone locks you out.".to_string()
        ));
        let phone = editor.map().resources()[0].id().clone();
        editor.set_role(&phone, crate::editor::Role::Excluded);
        assert!(lines(&editor).contains(
            &"Add another way into Email account. You are locked out of it now. It would also \
              bring back Bank account."
                .to_string()
        ));
        // Not all the ways in are written down: the result is not a clear no.
        for (role, line) in [
            (
                crate::editor::Role::Excluded,
                "Add another way into Email account. No way in that you wrote down works now: \
                 check if you forgot one. It would also bring back Bank account.",
            ),
            (
                crate::editor::Role::Initial,
                "Add a second way into Email account. Losing Phone closes every way in you wrote \
                 down.",
            ),
        ] {
            let email = ResourceId::new("email".to_string()).expect("valid");
            editor
                .set_coverage(&email, DocumentationCoverage::Incomplete)
                .expect("in the example");
            editor.set_role(&phone, role);
            assert!(lines(&editor).contains(&line.to_string()), "{line}");
        }
        editor.open_example(&crate::examples::EXAMPLES[1]);
        assert_eq!(
            lines(&editor)[0],
            "Add a way into Recovery email that does not need Main email. Lose Main email, and \
             each waits for the other."
        );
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
                let icon = describe(status, &Editor::default()).0;
                assert!(fonts.has_glyphs(&font, icon), "no glyph for {icon}");
            }
            for other in ["⚠", "⛶", "−", "•", "⏴", "⏵", "☐"] {
                assert!(fonts.has_glyphs(&font, other), "no glyph for {other}");
            }
        });
    }
}
