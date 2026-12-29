// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fictional maps to try before drawing one: each shows a common way to be
//! locked out in three steps, with one button to press at each.
//!
//! The maps are ordinary map files, read by the library as any other. The
//! steps change the map as the user could, so everything stays editable.

use eframe::egui::{self, RichText};
use opsecmap::ResourceId;

use crate::editor::{Editor, Role};

/// A fictional map, and the steps that show its point.
#[derive(Debug, PartialEq, Eq)]
pub struct Example {
    pub label: &'static str,
    /// What the example shows, in one line, for its button.
    pub summary: &'static str,
    /// The map file.
    pub json: &'static str,
    /// Every step but the last has something to press.
    steps: &'static [Step],
}

#[derive(Debug, PartialEq, Eq)]
struct Step {
    text: &'static str,
    /// The button, and what it does before the next step.
    next: Option<(&'static str, Do)>,
}

#[derive(Debug, PartialEq, Eq)]
enum Do {
    /// Marks this resource as lost.
    Lose(&'static str),
    /// Adds printed backup codes, at hand, and a route `label` that opens
    /// `target` with them and `also`.
    AddCodes {
        target: &'static str,
        also: &'static [&'static str],
        label: &'static str,
    },
}

pub const EXAMPLES: &[Example] = &[
    Example {
        label: "You lose your phone",
        summary: "The authenticator and the email app are on the same phone",
        json: include_str!("examples/lost-phone.json"),
        steps: &[
            Step {
                text: "Everything is green. As for many people, the phone holds both the \
                       authenticator and the email app. What if you lose it?",
                next: Some(("Lose the phone", Do::Lose("phone"))),
            },
            Step {
                text: "You still know both passwords, and you are locked out: the code and the \
                       open email were on the phone, and the bank confirms by email.",
                next: Some((
                    "Add printed backup codes",
                    Do::AddCodes {
                        target: "email",
                        also: &["email-password"],
                        label: "Sign in with password and backup code",
                    },
                )),
            },
            Step {
                text: "One sheet of paper at home opens the email again, and the bank with it. \
                       It has to be there before the phone is gone. How about your accounts?",
                next: None,
            },
        ],
    },
    Example {
        label: "Two emails in a circle",
        summary: "The recovery email can only be recovered through the main one",
        json: include_str!("examples/recovery-loop.json"),
        steps: &[
            Step {
                text: "Both emails are green, and each can recover the other. The ⚠ says there \
                       is a catch. What if you lose the phone?",
                next: Some(("Lose the phone", Do::Lose("phone"))),
            },
            Step {
                text: "To open either one you need the other first. Nobody notices this circle \
                       until they are locked out.",
                next: Some((
                    "Add printed backup codes for the recovery email",
                    Do::AddCodes {
                        target: "recovery-email",
                        also: &[],
                        label: "Sign in with a backup code",
                    },
                )),
            },
            Step {
                text: "The recovery email now opens by itself, and opens the main one. The ⚠ is \
                       gone. Do your emails wait for each other too?",
                next: None,
            },
        ],
    },
];

/// The example on screen, and how far its steps got.
#[derive(Debug, Clone, Copy)]
pub struct Tour {
    example: &'static Example,
    step: usize,
}

impl Tour {
    #[must_use]
    pub fn new(example: &'static Example) -> Self {
        Tour { example, step: 0 }
    }
}

/// Does the current step of the editor's example and moves to the next. If the
/// user changed the map so that it cannot be done, the editor says why and the
/// step stays.
fn advance(editor: &mut Editor) -> Result<(), String> {
    let Some(tour) = editor.tour() else {
        return Ok(());
    };
    let Some((_, action)) = &tour.example.steps[tour.step].next else {
        return Ok(());
    };
    let id = |id: &str| ResourceId::new(id.to_string()).map_err(|e| e.to_string());
    // The steps alone leave nothing worth saving.
    let untouched = !editor.changed();
    match action {
        Do::Lose(lost) => editor.set_role(&id(lost)?, Role::Excluded),
        Do::AddCodes {
            target,
            also,
            label,
        } => {
            let codes = editor.create_resource("Printed backup codes")?;
            let mut needs = also.iter().map(|a| id(a)).collect::<Result<Vec<_>, _>>()?;
            needs.push(codes.clone());
            if let Err(message) = editor.add_route("backup-codes", target, &needs, label) {
                let _ = editor.remove_resource(&codes);
                editor.report(message.clone());
                return Err(message);
            }
            editor.set_role(&codes, Role::Initial);
        }
    }
    if untouched {
        editor.mark_saved();
    }
    editor.set_tour(Some(Tour {
        step: tour.step + 1,
        ..tour
    }));
    Ok(())
}

/// The steps of the example on screen, if there is one, in a bar over the
/// window. Returns whether the user wants a map of their own.
pub fn bar(ui: &mut egui::Ui, editor: &mut Editor) -> bool {
    let Some(tour) = editor.tour() else {
        return false;
    };
    let step = &tour.example.steps[tour.step];
    let mut own_map = false;
    egui::Panel::top("example").show(ui, |ui| {
        ui.add_space(6.0);
        ui.strong(format!(
            "Example: {} ({} of {})",
            tour.example.label,
            tour.step + 1,
            tour.example.steps.len()
        ));
        ui.label(step.text);
        ui.horizontal_wrapped(|ui| {
            if let Some((button, _)) = &step.next {
                if ui.button(RichText::new(*button).strong()).clicked() {
                    // A refusal stays in the editor, shown at the top.
                    let _ = advance(editor);
                }
                own_map = ui.button("Skip to my own map").clicked();
            } else {
                own_map = ui
                    .button(RichText::new("Start my own map").strong())
                    .clicked();
            }
            if ui
                .button("Hide these steps")
                .on_hover_text("Keep the example on screen, to change it freely")
                .clicked()
            {
                editor.set_tour(None);
            }
        });
        ui.add_space(6.0);
    });
    own_map
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use opsecmap::{ResourceId, ResourceStatus};

    use super::{advance, EXAMPLES};
    use crate::editor::Editor;

    fn open(editor: &Editor, id: &str) -> bool {
        let id = ResourceId::new(id.to_string()).expect("valid");
        assert!(editor.map().find(&id).is_some());
        matches!(
            editor.status(&id),
            ResourceStatus::AvailableAtStart | ResourceStatus::AccessibleVia(_)
        )
    }

    fn started(n: usize) -> Editor {
        let mut editor = Editor::default();
        editor.open_example(&EXAMPLES[n]);
        assert_eq!(editor.error(), None);
        editor
    }

    #[test]
    fn a_lost_phone_locks_the_accounts_and_the_codes_open_them() {
        let mut editor = started(0);
        let accounts = |editor: &Editor| ["email", "bank"].map(|id| open(editor, id));
        assert_eq!(accounts(&editor), [true, true]);
        advance(&mut editor).expect("the phone is there");
        assert_eq!(accounts(&editor), [false, false]);
        assert!(open(&editor, "email-password"), "still known");
        advance(&mut editor).expect("the email is there");
        assert_eq!(accounts(&editor), [true, true]);
        assert!(!open(&editor, "authenticator"));
        assert!(!editor.changed(), "nothing to save after the steps alone");
        advance(&mut editor).expect("the last step does nothing");
    }

    #[test]
    fn two_emails_in_a_circle_need_a_way_from_outside() {
        let mut editor = started(1);
        let emails = |editor: &Editor| ["email", "recovery-email"].map(|id| open(editor, id));
        assert_eq!(emails(&editor), [true, true]);
        assert_eq!(editor.circular().len(), 1);
        advance(&mut editor).expect("the phone is there");
        assert_eq!(emails(&editor), [false, false]);
        advance(&mut editor).expect("the recovery email is there");
        assert_eq!(emails(&editor), [true, true]);
        assert_eq!(editor.circular(), [], "the circle is broken");
    }

    #[test]
    fn a_step_that_cannot_be_done_says_why_and_stays() {
        let mut editor = started(0);
        advance(&mut editor).expect("the phone is there");
        for route in ["bank-login", "email-login", "email-app"] {
            let route = opsecmap::RouteId::new(route.to_string()).expect("valid");
            editor.remove_route(&route).expect("in the example");
        }
        let email = ResourceId::new("email".to_string()).expect("valid");
        editor.remove_resource(&email).expect("no route uses it");
        let before = editor.map().resources().len();
        assert!(advance(&mut editor).is_err());
        assert!(editor.error().is_some());
        assert_eq!(editor.map().resources().len(), before, "no codes left over");
        assert_eq!(editor.tour().expect("still on").step, 1);
        assert!(editor.changed(), "the user's own changes are not forgotten");
    }

    #[test]
    fn another_map_ends_the_example() {
        let mut editor = started(0);
        assert!(editor.tour().is_some());
        editor.replace_map(
            opsecmap::DependencyMap::new(),
            &opsecmap::Scenario::default(),
        );
        assert!(editor.tour().is_none());
    }
}
