// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The map being edited, its scenario, and their evaluation.
//!
//! Every change goes through the library's constructors, as in the CLI: a
//! refused change leaves the map as it was and keeps the library's message.
//! After every change the layout and the evaluation are computed again, so
//! what the window draws always matches the map. Nothing here needs a window,
//! so the tests call it directly.

use std::collections::HashMap;

use opsecmap::{
    layout, DependencyMap, DocumentationCoverage, Evaluation, Layout, Resource, ResourceId,
    ResourceStatus, Route, RouteId, Scenario,
};

/// What the scenario assumes about one resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    /// Nothing: it is accessible only if a route reaches it.
    #[default]
    NotAssumed,
    /// Available at the start of the scenario.
    Initial,
    /// Lost: never available, not even through a route.
    Excluded,
}

impl Role {
    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// The role a click moves to: not assumed, then initial, then excluded,
    /// then back to not assumed.
    #[must_use]
    pub fn next(self) -> Role {
        match self {
            Role::NotAssumed => Role::Initial,
            Role::Initial => Role::Excluded,
            Role::Excluded => Role::NotAssumed,
        }
    }
}

/// The map, the scenario's roles, and what follows from them.
#[derive(Debug)]
pub struct Editor {
    map: DependencyMap,
    /// Resources not in this table are [`Role::NotAssumed`].
    roles: HashMap<ResourceId, Role>,
    layout: Layout,
    /// The scenario built from the roles, and its evaluation. `Evaluation`
    /// owns its data, so it can live next to the map; only the
    /// `ResourceStatus` values it hands out borrow from it. `None` only if
    /// the library refused the scenario, which the roles never allow.
    evaluated: Option<(Scenario, Evaluation)>,
    error: Option<String>,
    changed: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Editor::with_map(DependencyMap::new())
    }
}

/// The result of an editing action: `Err` holds the message to show.
type Outcome = Result<(), String>;

impl Editor {
    /// An editor over `map`, with an empty scenario and nothing changed.
    #[must_use]
    pub fn with_map(map: DependencyMap) -> Self {
        let mut editor = Editor {
            layout: layout(&map),
            map,
            roles: HashMap::new(),
            evaluated: None,
            error: None,
            changed: false,
        };
        editor.refresh();
        editor
    }

    #[must_use]
    pub fn map(&self) -> &DependencyMap {
        &self.map
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    #[must_use]
    pub fn evaluation(&self) -> Option<&Evaluation> {
        self.evaluated.as_ref().map(|(_, evaluation)| evaluation)
    }

    /// The status of `id` under the current scenario, by the library's rule.
    #[must_use]
    pub fn status(&self, id: &ResourceId) -> ResourceStatus<'_> {
        match &self.evaluated {
            Some((scenario, evaluation)) => evaluation.status(scenario, id),
            None => ResourceStatus::Undetermined,
        }
    }

    #[must_use]
    pub fn role(&self, id: &ResourceId) -> Role {
        self.roles.get(id).copied().unwrap_or_default()
    }

    /// The message of the last refused action, until the next one succeeds.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// The map changed since it was opened, saved or created.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.changed
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// Records that the map was saved, as it is now.
    pub fn mark_saved(&mut self) {
        self.changed = false;
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// Replaces the map with an opened one, and clears the scenario.
    pub fn replace_map(&mut self, map: DependencyMap) {
        *self = Editor::with_map(map);
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// Shows `message` as the current error, for failures outside the map
    /// such as a file that cannot be read.
    pub fn report(&mut self, message: String) {
        self.error = Some(message);
    }

    pub fn add_resource(&mut self, id: &str, label: &str) -> Outcome {
        self.change(|map| {
            let resource =
                Resource::new(resource_id(id)?, label.to_string()).map_err(|e| e.to_string())?;
            map.insert(resource).map_err(|e| e.to_string())
        })
    }

    pub fn add_route(
        &mut self,
        id: &str,
        target: &str,
        prerequisites: &[ResourceId],
        label: &str,
    ) -> Outcome {
        self.change(|map| {
            let id = RouteId::new(id.to_string()).map_err(|e| e.to_string())?;
            let route = Route::new(
                id,
                label.to_string(),
                resource_id(target)?,
                prerequisites.to_vec(),
            )
            .map_err(|e| e.to_string())?;
            map.insert_route(route).map_err(|e| e.to_string())
        })
    }

    pub fn set_coverage(&mut self, id: &ResourceId, coverage: DocumentationCoverage) -> Outcome {
        self.change(|map| map.set_coverage(id, coverage).map_err(|e| e.to_string()))
    }

    pub fn remove_resource(&mut self, id: &ResourceId) -> Outcome {
        self.change(|map| map.remove_resource(id).map(drop).map_err(|e| e.to_string()))?;
        self.roles.remove(id);
        self.refresh();
        Ok(())
    }

    pub fn remove_route(&mut self, id: &RouteId) -> Outcome {
        self.change(|map| map.remove_route(id).map(drop).map_err(|e| e.to_string()))
    }

    /// Sets the role of `id` in the scenario and evaluates again. The roles
    /// are not part of the map, so this does not count as a change to save.
    pub fn set_role(&mut self, id: &ResourceId, role: Role) {
        if self.map.find(id).is_none() {
            return;
        }
        if role == Role::NotAssumed {
            self.roles.remove(id);
        } else {
            self.roles.insert(id.clone(), role);
        }
        self.refresh();
    }

    #[allow(dead_code, reason = "used in the later steps, I3 to I7")]
    /// Moves `id` to its next role, as a click on its node does.
    pub fn cycle_role(&mut self, id: &ResourceId) {
        self.set_role(id, self.role(id).next());
    }

    /// Applies `edit` to the map. On success the layout and evaluation are
    /// computed again; on failure the map is unchanged, because each library
    /// operation either succeeds completely or changes nothing.
    fn change(&mut self, edit: impl FnOnce(&mut DependencyMap) -> Outcome) -> Outcome {
        match edit(&mut self.map) {
            Ok(()) => {
                self.error = None;
                self.changed = true;
                self.layout = layout(&self.map);
                self.refresh();
                Ok(())
            }
            Err(message) => {
                self.error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Builds the scenario from the roles, in map order, and evaluates it.
    fn refresh(&mut self) {
        let mut initial = Vec::new();
        let mut excluded = Vec::new();
        for resource in self.map.resources() {
            match self.role(resource.id()) {
                Role::Initial => initial.push(resource.id().clone()),
                Role::Excluded => excluded.push(resource.id().clone()),
                Role::NotAssumed => {}
            }
        }
        // Each resource has one role and is in the map, so the library
        // accepts this scenario; a refusal is still shown, never ignored.
        self.evaluated = match Scenario::new(initial, excluded) {
            Ok(scenario) => match Evaluation::evaluate(&self.map, &scenario) {
                Ok(evaluation) => Some((scenario, evaluation)),
                Err(e) => {
                    self.error = Some(e.to_string());
                    None
                }
            },
            Err(e) => {
                self.error = Some(e.to_string());
                None
            }
        };
    }
}

fn resource_id(id: &str) -> Result<ResourceId, String> {
    ResourceId::new(id.to_string()).map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use opsecmap::{
        from_json, to_json, DocumentationCoverage, ResourceId, ResourceStatus, RouteId,
    };

    use super::{Editor, Role};

    fn id(value: &str) -> ResourceId {
        ResourceId::new(value.to_string()).expect("test ID must be valid")
    }

    /// The fictional example of the plan: email by login or recovery sheet,
    /// bank by email and phone.
    fn example() -> Editor {
        let mut editor = Editor::default();
        for name in ["email", "password-store", "phone", "recovery-sheet", "bank"] {
            editor
                .add_resource(name, &format!("Test {name}"))
                .expect("test resource must be added");
        }
        for (route, target, prerequisites) in [
            ("email-login", "email", vec!["password-store", "phone"]),
            ("email-recovery", "email", vec!["recovery-sheet"]),
            ("bank-login", "bank", vec!["email", "phone"]),
        ] {
            let prerequisites: Vec<ResourceId> = prerequisites.into_iter().map(id).collect();
            editor
                .add_route(route, target, &prerequisites, &format!("Test {route}"))
                .expect("test route must be added");
        }
        editor
    }

    #[test]
    fn edits_update_the_layout_and_mark_the_map_changed() {
        let mut editor = Editor::default();
        assert!(!editor.changed());
        assert_eq!(editor.layout().nodes().len(), 0);

        let editor_with_map = example();
        assert!(editor_with_map.changed());
        assert_eq!(editor_with_map.layout().nodes().len(), 8);
        assert_eq!(editor_with_map.layout().layer_count(), 5);

        editor.mark_saved();
        assert!(!editor.changed());
    }

    #[test]
    fn a_refused_edit_keeps_the_map_and_shows_the_library_message() {
        let mut editor = example();
        let before = to_json(editor.map()).expect("map must serialize");

        let message = editor
            .add_route("to-nowhere", "missing", &[id("phone")], "Test")
            .expect_err("a route to a missing resource must be refused");
        assert!(message.contains("missing"), "{message}");
        assert_eq!(editor.error(), Some(message.as_str()));
        assert!(editor.add_resource("  ", "Blank").is_err());
        assert!(
            editor.remove_resource(&id("phone")).is_err(),
            "phone is in use"
        );
        assert_eq!(to_json(editor.map()).expect("map must serialize"), before);

        editor
            .set_coverage(&id("email"), DocumentationCoverage::Complete)
            .expect("coverage must be set");
        assert_eq!(editor.error(), None, "a success clears the error");
    }

    #[test]
    fn roles_give_the_same_statuses_as_the_cli() {
        let mut editor = example();
        editor.set_role(&id("password-store"), Role::Initial);
        editor.set_role(&id("recovery-sheet"), Role::Initial);
        editor.set_role(&id("phone"), Role::Excluded);

        let email_recovery = RouteId::new("email-recovery".to_string()).expect("valid ID");
        assert_eq!(
            editor.status(&id("email")),
            ResourceStatus::AccessibleVia(&email_recovery)
        );
        assert_eq!(
            editor.status(&id("password-store")),
            ResourceStatus::AvailableAtStart
        );
        assert_eq!(editor.status(&id("phone")), ResourceStatus::Excluded);
        assert_eq!(editor.status(&id("bank")), ResourceStatus::Undetermined);
        let blocked = editor
            .evaluation()
            .expect("the scenario must be evaluated")
            .blocked_routes();
        assert_eq!(blocked.len(), 1);
        assert_eq!(blocked[0].missing(), [id("phone")]);
        assert!(editor.changed(), "roles do not reset the changed flag");
    }

    #[test]
    fn a_click_cycles_through_the_roles() {
        let mut editor = example();
        let phone = id("phone");
        for expected in [Role::Initial, Role::Excluded, Role::NotAssumed] {
            editor.cycle_role(&phone);
            assert_eq!(editor.role(&phone), expected);
        }
        editor.set_role(&id("not-in-the-map"), Role::Initial);
        assert_eq!(editor.role(&id("not-in-the-map")), Role::NotAssumed);
    }

    #[test]
    fn removing_a_resource_forgets_its_role() {
        let mut editor = example();
        let bank = id("bank");
        editor.set_role(&bank, Role::Excluded);
        editor
            .remove_route(&RouteId::new("bank-login".to_string()).expect("valid ID"))
            .expect("route must be removed");
        editor
            .remove_resource(&bank)
            .expect("resource must be removed");

        assert_eq!(editor.role(&bank), Role::NotAssumed);
        editor
            .add_resource("bank", "Test bank")
            .expect("resource must be added again");
        assert_eq!(editor.role(&bank), Role::NotAssumed);
    }

    #[test]
    fn replacing_the_map_clears_the_scenario_and_the_changed_flag() {
        let mut editor = example();
        editor.set_role(&id("phone"), Role::Excluded);
        let map = from_json(&to_json(editor.map()).expect("map must serialize"))
            .expect("map must read back");

        editor.replace_map(map);
        assert!(!editor.changed());
        assert_eq!(editor.role(&id("phone")), Role::NotAssumed);
        assert_eq!(editor.status(&id("phone")), ResourceStatus::Undetermined);
    }
}
