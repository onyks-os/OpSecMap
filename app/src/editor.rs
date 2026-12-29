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
    circular_routes, from_json_with_scenario, group_losses, layout, losses, lost_with, suggestions,
    BlockedRoute, DependencyMap, DocumentationCoverage, Evaluation, Group, GroupLoss, Layout, Loss,
    Resource, ResourceId, ResourceStatus, Route, RouteId, Scenario, Suggestion,
};

use crate::examples::{Example, Tour};
use crate::templates::{self, Template};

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

/// Whether a route can be taken in the current scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteState {
    /// Everything it needs is accessible.
    Open,
    /// Something it needs may not be: its documentation is not complete.
    Unknown,
    /// Something it needs is lost or not accessible.
    Closed,
}

/// The map, the scenario's roles, and what follows from them.
#[derive(Debug)]
pub struct Editor {
    map: DependencyMap,
    /// Resources not in this table are [`Role::NotAssumed`].
    roles: HashMap<ResourceId, Role>,
    /// The roles in the saved file.
    saved_roles: HashMap<ResourceId, Role>,
    layout: Layout,
    /// The routes that go in a circle: see [`circular_routes`].
    circular: Vec<BlockedRoute>,
    /// For each resource available at the start, what losing it would cost.
    losses: Vec<Loss>,
    /// The same for the groups of things kept together.
    group_losses: Vec<GroupLoss>,
    /// What to do about the weak points.
    suggestions: Vec<Suggestion>,
    /// The steps of the example on screen, until another map replaces it.
    tour: Option<Tour>,
    /// The scenario built from the roles, and its evaluation. `Evaluation`
    /// owns its data, so it can live next to the map; only the
    /// `ResourceStatus` values it hands out borrow from it. `None` only if
    /// the library refused the scenario, which the roles never allow.
    evaluated: Option<(Scenario, Evaluation)>,
    error: Option<String>,
    /// Which version of the map this is: every change gets a new number, and
    /// undo brings an old one back, so the map is unchanged exactly when this
    /// is the saved version.
    version: u64,
    saved_version: u64,
    /// The last number given to a version.
    last_version: u64,
    /// Earlier states, the most recent last, and states undone.
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// How many maps replaced the first one: the graph fits a new map in
    /// view when this changes.
    generation: u64,
}

/// The map and the roles at one point, to go back to. The roles are kept
/// with the map because removing a resource also forgets its role.
#[derive(Debug, Clone)]
struct Snapshot {
    map: DependencyMap,
    roles: HashMap<ResourceId, Role>,
    version: u64,
}

/// How many changes can be undone. The copies share their texts: a hundred of
/// a map with fifty resources take about 0.7 MB.
const UNDO_LIMIT: usize = 100;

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
            circular: circular_routes(&map),
            losses: Vec::new(),
            group_losses: Vec::new(),
            suggestions: Vec::new(),
            tour: None,
            map,
            roles: HashMap::new(),
            saved_roles: HashMap::new(),
            evaluated: None,
            error: None,
            version: 0,
            saved_version: 0,
            last_version: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            generation: 0,
        };
        editor.refresh();
        editor
    }

    #[must_use]
    pub fn map(&self) -> &DependencyMap {
        &self.map
    }

    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    #[must_use]
    pub fn evaluation(&self) -> Option<&Evaluation> {
        self.evaluated.as_ref().map(|(_, evaluation)| evaluation)
    }

    /// The scenario the roles make. `None` only if the library refused it,
    /// which the roles never allow.
    #[must_use]
    pub fn scenario(&self) -> Option<&Scenario> {
        self.evaluated.as_ref().map(|(scenario, _)| scenario)
    }

    /// The status of `id` under the current scenario, by the library's rule.
    #[must_use]
    pub fn status(&self, id: &ResourceId) -> ResourceStatus<'_> {
        match &self.evaluated {
            Some((scenario, evaluation)) => evaluation.status(scenario, id),
            None => ResourceStatus::Undetermined,
        }
    }

    /// Whether `route` can be taken, and the prerequisites that say no. `None`
    /// while the scenario starts from nothing: every route would be closed.
    #[must_use]
    pub fn route_state(&self, route: &RouteId) -> Option<(RouteState, Vec<&ResourceId>)> {
        let route = self.map.find_route(route)?;
        let (scenario, _) = self.evaluated.as_ref()?;
        if scenario.initially_available().is_empty() {
            return None;
        }
        let mut state = RouteState::Open;
        let mut missing = Vec::new();
        for id in route.prerequisites() {
            match self.status(id) {
                ResourceStatus::AvailableAtStart | ResourceStatus::AccessibleVia(_) => continue,
                ResourceStatus::Undetermined if state == RouteState::Open => {
                    state = RouteState::Unknown;
                }
                ResourceStatus::Undetermined => {}
                ResourceStatus::Excluded | ResourceStatus::NotAccessible => {
                    state = RouteState::Closed;
                }
            }
            missing.push(id);
        }
        Some((state, missing))
    }

    /// The routes that go in a circle, each with the prerequisites that
    /// depend on its own target.
    #[must_use]
    pub fn circular(&self) -> &[BlockedRoute] {
        &self.circular
    }

    /// The resources available at the start, each with what stops being
    /// accessible if it is lost too.
    #[must_use]
    pub fn losses(&self) -> &[Loss] {
        &self.losses
    }

    /// The groups that still have something accessible, each with what else
    /// stops being accessible if all of it is lost.
    #[must_use]
    pub fn group_losses(&self) -> &[GroupLoss] {
        &self.group_losses
    }

    /// What to do about the weak points, the most urgent first.
    #[must_use]
    pub fn suggestions(&self) -> &[Suggestion] {
        &self.suggestions
    }

    /// What stops being accessible if `id` is lost too.
    #[must_use]
    pub fn lost_with(&self, id: &ResourceId) -> Vec<ResourceId> {
        self.evaluated
            .as_ref()
            .and_then(|(scenario, _)| lost_with(&self.map, scenario, id).ok())
            .unwrap_or_default()
    }

    /// The labels of `ids`, separated by commas.
    #[must_use]
    pub fn labels_of<'a>(&'a self, ids: impl IntoIterator<Item = &'a ResourceId>) -> String {
        let labels: Vec<&str> = ids.into_iter().map(|id| self.label_of(id)).collect();
        labels.join(", ")
    }

    /// The label of route `id`, or the ID itself if it is not in the map.
    #[must_use]
    pub fn route_label_of<'a>(&'a self, id: &'a RouteId) -> &'a str {
        self.map.find_route(id).map_or(id.as_str(), Route::label)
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

    /// The map or the scenario changed since it was opened, saved or created.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.version != self.saved_version || self.roles != self.saved_roles
    }

    /// Records that the map and the scenario were saved, as they are now.
    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
        self.saved_roles.clone_from(&self.roles);
    }

    /// Whether there is a change to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is an undone change to do again.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Goes back to the map and roles before the last change. Returns false
    /// if there was nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(earlier) = self.undo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.redo.push(now);
        self.restore(earlier);
        true
    }

    /// Does again the last change undone. Returns false if there was none.
    pub fn redo(&mut self) -> bool {
        let Some(later) = self.redo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.undo.push(now);
        self.restore(later);
        true
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            map: self.map.clone(),
            roles: self.roles.clone(),
            version: self.version,
        }
    }

    /// Brings back the map of `snapshot`. The roles are the scenario, not
    /// the map, so the current ones stay; a resource that comes back gets
    /// back the role it had, unless it has one now.
    fn restore(&mut self, snapshot: Snapshot) {
        self.map = snapshot.map;
        let map = &self.map;
        self.roles
            .retain(|id, _| map.resources().iter().any(|r| r.id() == id));
        for (id, role) in snapshot.roles {
            if map.resources().iter().any(|r| r.id() == &id) {
                self.roles.entry(id).or_insert(role);
            }
        }
        self.version = snapshot.version;
        self.error = None;
        self.rebuild();
    }

    /// Replaces the map and the scenario with opened ones.
    pub fn replace_map(&mut self, map: DependencyMap, scenario: &Scenario) {
        let generation = self.generation.wrapping_add(1);
        *self = Editor::with_map(map);
        self.generation = generation;
        self.set_roles(scenario.initially_available(), Role::Initial);
        self.set_roles(scenario.excluded(), Role::Excluded);
        self.mark_saved();
    }

    /// Replaces the map with an example, and starts its steps.
    pub fn open_example(&mut self, example: &'static Example) {
        match from_json_with_scenario(example.json) {
            Ok((map, scenario)) => {
                self.replace_map(map, &scenario);
                self.tour = Some(Tour::new(example));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// The example on screen, if its steps are shown.
    #[must_use]
    pub fn tour(&self) -> Option<Tour> {
        self.tour
    }

    pub fn set_tour(&mut self, tour: Option<Tour>) {
        self.tour = tour;
    }

    /// Changes each time the map is replaced by a new or opened one.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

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

    /// Notes that `members` are kept together under `name`.
    pub fn add_group(&mut self, name: &str, members: &[ResourceId]) -> Outcome {
        self.change(|map| {
            let group =
                Group::new(name.trim().to_string(), members.to_vec()).map_err(|e| e.to_string())?;
            map.insert_group(group).map_err(|e| e.to_string())
        })
    }

    pub fn remove_group(&mut self, name: &str) -> Outcome {
        self.change(|map| map.remove_group(name).map(drop).map_err(|e| e.to_string()))
    }

    /// Adds a resource called `label`, with an ID made from it: the user of
    /// the graph names things, and never types an ID. Returns the new ID.
    pub fn create_resource(&mut self, label: &str) -> Result<ResourceId, String> {
        let id = self.resource_id_for(label);
        self.add_resource(&id, label)?;
        resource_id(&id)
    }

    /// The ID [`Editor::create_resource`] would give a resource called
    /// `label`: made from it, and not taken yet.
    #[must_use]
    pub fn resource_id_for(&self, label: &str) -> String {
        unique(&slug(label, "resource"), |candidate| {
            self.map
                .resources()
                .iter()
                .any(|r| r.id().as_str() == candidate)
        })
    }

    /// Adds a resource from the side form: `label` is required, `id` is
    /// made from it when left blank.
    pub fn add_named_resource(&mut self, id: &str, label: &str) -> Outcome {
        match (id.trim(), label.trim()) {
            ("", "") => self.refuse("type a name for the resource".to_string()),
            ("", _) => self.create_resource(label.trim()).map(drop),
            (id, _) => self.add_resource(id, label.trim()),
        }
    }

    /// The label a route gets when none is typed: what it needs, then what
    /// it reaches, as in "Phone + Password manager to Email".
    #[must_use]
    pub fn route_label_for(&self, target: &ResourceId, prerequisites: &[ResourceId]) -> String {
        let needs: Vec<&str> = prerequisites.iter().map(|p| self.label_of(p)).collect();
        format!("{} to {}", needs.join(" + "), self.label_of(target))
    }

    /// The ID a route gets when none is typed: made from `label`, and not
    /// taken yet.
    #[must_use]
    pub fn route_id_for(&self, label: &str) -> String {
        unique(&slug(label, "route"), |candidate| {
            self.map
                .routes()
                .iter()
                .any(|r| r.id().as_str() == candidate)
        })
    }

    /// Adds a route from the side form. Only `target` and `prerequisites`
    /// are required: a blank `label` is made from them, and a blank `id`
    /// from the label.
    pub fn add_named_route(
        &mut self,
        id: &str,
        label: &str,
        target: Option<&ResourceId>,
        prerequisites: &[ResourceId],
    ) -> Outcome {
        let Some(target) = target else {
            return self.refuse("choose the resource the route reaches".to_string());
        };
        if prerequisites.is_empty() {
            return self.refuse("tick at least one resource the route needs".to_string());
        }
        let label = match label.trim() {
            "" => self.route_label_for(target, prerequisites),
            typed => typed.to_string(),
        };
        let id = match id.trim() {
            "" => self.route_id_for(&label),
            typed => typed.to_string(),
        };
        self.add_route(&id, target.as_str(), prerequisites, &label)
    }

    /// Adds `template` and what it needs (see [`templates`]), keeping every
    /// resource and route already in the map. Returns how many resources
    /// were added. If the library refuses any part, nothing is added.
    pub fn apply_template(&mut self, template: &'static Template) -> Result<usize, String> {
        let bundle = templates::closure(template);
        let new_resources: Vec<&Template> = bundle
            .iter()
            .copied()
            .filter(|t| self.map.resources().iter().all(|r| r.id().as_str() != t.id))
            .collect();
        let new_routes: Vec<(&Template, &templates::RouteSpec)> = bundle
            .iter()
            .flat_map(|t| t.routes.iter().map(move |route| (*t, route)))
            .filter(|(_, route)| {
                self.map
                    .routes()
                    .iter()
                    .all(|r| r.id().as_str() != route.id)
            })
            .collect();
        if new_resources.is_empty() && new_routes.is_empty() {
            self.refuse(format!(
                "everything in {} is already in the map",
                template.label
            ))?;
        }
        let added = new_resources.len();
        self.change(|map| {
            let (mut resources, mut routes) = (Vec::new(), Vec::new());
            let mut add = || -> Outcome {
                for t in &new_resources {
                    let resource = Resource::new(resource_id(t.id)?, t.label.to_string())
                        .map_err(|e| e.to_string())?;
                    map.insert(resource).map_err(|e| e.to_string())?;
                    resources.push(resource_id(t.id)?);
                }
                for (target, spec) in &new_routes {
                    let needs = spec
                        .needs
                        .iter()
                        .map(|need| resource_id(need))
                        .collect::<Result<Vec<_>, _>>()?;
                    let id = RouteId::new(spec.id.to_string()).map_err(|e| e.to_string())?;
                    let route = Route::new(
                        id.clone(),
                        spec.label.to_string(),
                        resource_id(target.id)?,
                        needs,
                    )
                    .map_err(|e| e.to_string())?;
                    map.insert_route(route).map_err(|e| e.to_string())?;
                    routes.push(id);
                }
                Ok(())
            };
            let outcome = add();
            if outcome.is_err() {
                // Undo in reverse: routes first, so the resources are free.
                for id in routes.iter().rev() {
                    let _ = map.remove_route(id);
                }
                for id in resources.iter().rev() {
                    let _ = map.remove_resource(id);
                }
            }
            outcome
        })?;
        Ok(added)
    }

    /// Adds the customer support of `account` as a way into it: a resource
    /// that stands for "support accepts that it is me", reached with an ID
    /// document until the user writes what they really ask for.
    ///
    /// Each account has its own, because one company's support cannot open
    /// another's account. It is a resource and not only a route so that the
    /// scenario can say that support refused.
    pub fn add_support(&mut self, account: &ResourceId) -> Outcome {
        const ID_DOCUMENT: &str = "id-document";
        let label = format!("Support for {}", self.label_of(account));
        let support = resource_id(&format!("{}-support", account.as_str()))?;
        if self.map.find(&support).is_some() {
            return self.refuse(format!("{} is already in the map", support.as_str()));
        }
        let reset = self.route_id_for(&format!("{}-reset", support.as_str()));
        let identity = self.route_id_for(&format!("{}-identity", support.as_str()));
        let document = resource_id(ID_DOCUMENT)?;
        self.change(|map| {
            let resource = Resource::new(support.clone(), label).map_err(|e| e.to_string())?;
            map.insert(resource).map_err(|e| e.to_string())?;
            let mut routes = vec![(reset, "Support gives access back", account, &support)];
            // An ID document that needed its own support would go in a circle.
            if *account != document {
                if map.find(&document).is_none() {
                    let name = templates::find(ID_DOCUMENT).map_or(ID_DOCUMENT, |t| t.label);
                    let resource = Resource::new(document.clone(), name.to_string())
                        .map_err(|e| e.to_string())?;
                    map.insert(resource).map_err(|e| e.to_string())?;
                }
                let label = "Prove who you are with an ID";
                routes.push((identity, label, &support, &document));
            }
            for (id, label, target, need) in routes {
                let id = RouteId::new(id).map_err(|e| e.to_string())?;
                let route = Route::new(id, label.to_string(), target.clone(), vec![need.clone()])
                    .map_err(|e| e.to_string())?;
                map.insert_route(route).map_err(|e| e.to_string())?;
            }
            Ok(())
        })
    }

    /// Changes the label of a resource; its ID stays.
    pub fn rename(&mut self, id: &ResourceId, label: &str) -> Outcome {
        self.change(|map| map.rename(id, label.to_string()).map_err(|e| e.to_string()))
    }

    /// Adds a route that reaches `to` with `from` alone, as dragging from one
    /// resource to another does. Its ID and label are made from the two.
    pub fn connect(&mut self, from: &ResourceId, to: &ResourceId) -> Outcome {
        if from == to {
            return self.refuse("a resource cannot be its own prerequisite".to_string());
        }
        let exists = self.map.routes().iter().any(|route| {
            route.target() == to && route.prerequisites() == std::slice::from_ref(from)
        });
        if exists {
            return self.refuse(format!(
                "a route to {} with {} alone already exists",
                to.as_str(),
                from.as_str()
            ));
        }
        let base = format!("{}-to-{}", from.as_str(), to.as_str());
        let id = unique(&slug(&base, "route"), |candidate| {
            self.map
                .routes()
                .iter()
                .any(|r| r.id().as_str() == candidate)
        });
        let label = format!("{} to {}", self.label_of(from), self.label_of(to));
        self.add_route(&id, to.as_str(), std::slice::from_ref(from), &label)
    }

    /// Adds `resource` to the prerequisites of `route`: the route then needs
    /// it too, as dropping a resource on a route does.
    pub fn add_prerequisite(&mut self, route: &RouteId, resource: &ResourceId) -> Outcome {
        self.rebuild_route(route, |_, target, prerequisites| {
            if prerequisites.contains(resource) {
                return Err(format!(
                    "{} already needs {}",
                    route.as_str(),
                    resource.as_str()
                ));
            }
            if target == resource {
                return Err(format!(
                    "{} cannot need the resource it reaches",
                    route.as_str()
                ));
            }
            prerequisites.push(resource.clone());
            Ok(())
        })
    }

    /// Removes `resource` from the prerequisites of `route`. The last one
    /// cannot go: a route with nothing to need would always be open.
    pub fn remove_prerequisite(&mut self, route: &RouteId, resource: &ResourceId) -> Outcome {
        self.rebuild_route(route, |_, _, prerequisites| {
            if prerequisites.len() == 1 {
                return Err(format!(
                    "{} needs at least one prerequisite: remove the route instead",
                    route.as_str()
                ));
            }
            prerequisites.retain(|p| p != resource);
            Ok(())
        })
    }

    /// Changes the label of a route; its ID stays.
    pub fn rename_route(&mut self, route: &RouteId, new_label: &str) -> Outcome {
        self.rebuild_route(route, |label, _, _| {
            *label = new_label.to_string();
            Ok(())
        })
    }

    /// Replaces `route` with a copy changed by `edit`. The new route is built
    /// and checked by the library before the old one is removed, so a refused
    /// change leaves the map as it was.
    fn rebuild_route(
        &mut self,
        route: &RouteId,
        edit: impl FnOnce(&mut String, &ResourceId, &mut Vec<ResourceId>) -> Outcome,
    ) -> Outcome {
        let Some(old) = self.map.find_route(route) else {
            return self.refuse(format!("route not found: {}", route.as_str()));
        };
        let (mut label, target, mut prerequisites) = (
            old.label().to_string(),
            old.target().clone(),
            old.prerequisites().to_vec(),
        );
        if let Err(message) = edit(&mut label, &target, &mut prerequisites) {
            return self.refuse(message);
        }
        self.change(|map| {
            let new = Route::new(route.clone(), label, target, prerequisites)
                .map_err(|e| e.to_string())?;
            let old = map.remove_route(route).map_err(|e| e.to_string())?;
            map.insert_route(new).map_err(|e| {
                // Put the old route back, so the map is unchanged.
                let _ = map.insert_route(old);
                e.to_string()
            })
        })
    }

    /// The label of resource `id`, or the ID itself if it has none.
    #[must_use]
    pub fn label_of<'a>(&'a self, id: &'a ResourceId) -> &'a str {
        self.map.find(id).map_or(id.as_str(), Resource::label)
    }

    /// Keeps `message` as the error to show, and returns it.
    fn refuse(&mut self, message: String) -> Outcome {
        self.error = Some(message.clone());
        Err(message)
    }

    /// Sets the role of `id` in the scenario and evaluates again. The roles
    /// are saved with the map, but undo leaves them as they are.
    pub fn set_role(&mut self, id: &ResourceId, role: Role) {
        self.set_roles(std::slice::from_ref(id), role);
    }

    /// Sets the role of all of `ids`, as when a bag is stolen.
    pub fn set_roles(&mut self, ids: &[ResourceId], role: Role) {
        for id in ids {
            if self.map.find(id).is_none() {
                continue;
            }
            if role == Role::NotAssumed {
                self.roles.remove(id);
            } else {
                self.roles.insert(id.clone(), role);
            }
        }
        self.refresh();
    }

    /// Moves `id` to its next role, as a click on its node does.
    pub fn cycle_role(&mut self, id: &ResourceId) {
        self.set_role(id, self.role(id).next());
    }

    /// Applies `edit` to the map. On success the layout and evaluation are
    /// computed again; on failure the map is unchanged, because each library
    /// operation either succeeds completely or changes nothing.
    fn change(&mut self, edit: impl FnOnce(&mut DependencyMap) -> Outcome) -> Outcome {
        let before = self.snapshot();
        match edit(&mut self.map) {
            Ok(()) => {
                if self.undo.len() == UNDO_LIMIT {
                    self.undo.remove(0);
                }
                self.undo.push(before);
                self.redo.clear();
                self.last_version += 1;
                self.version = self.last_version;
                self.error = None;
                self.rebuild();
                Ok(())
            }
            Err(message) => {
                // Whatever the edit did before it failed is undone.
                self.map = before.map;
                self.error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Computes again everything that follows from the map.
    fn rebuild(&mut self) {
        self.layout = layout(&self.map);
        self.circular = circular_routes(&self.map);
        self.refresh();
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
        self.losses = self
            .evaluated
            .as_ref()
            .and_then(|(scenario, _)| losses(&self.map, scenario).ok())
            .unwrap_or_default();
        self.group_losses = self
            .evaluated
            .as_ref()
            .and_then(|(scenario, _)| group_losses(&self.map, scenario).ok())
            .unwrap_or_default();
        self.suggestions = self
            .evaluated
            .as_ref()
            .and_then(|(scenario, _)| suggestions(&self.map, scenario).ok())
            .unwrap_or_default();
    }
}

/// An ID made from `text`: lower case, letters and digits kept, every other
/// run of characters turned into one `-`. `fallback` if nothing is left.
#[must_use]
pub fn slug(text: &str, fallback: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        fallback.to_string()
    } else {
        slug
    }
}

/// `base`, or `base-2`, `base-3`… : the first that `taken` says is free.
fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..=u32::MAX)
        .map(|n| format!("{base}-{n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| base.to_string())
}

fn resource_id(id: &str) -> Result<ResourceId, String> {
    ResourceId::new(id.to_string()).map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use opsecmap::{
        from_json, to_json, DocumentationCoverage, ResourceId, ResourceStatus, RouteId, Scenario,
    };

    use super::{slug, Editor, Role, RouteState};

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
    fn a_route_is_open_closed_or_not_known() {
        let mut editor = example();
        let (login, recovery) = (
            RouteId::new("email-login".to_string()).expect("valid ID"),
            RouteId::new("email-recovery".to_string()).expect("valid ID"),
        );
        assert_eq!(editor.route_state(&login), None, "nothing assumed yet");

        editor.set_role(&id("password-store"), Role::Initial);
        editor.set_role(&id("phone"), Role::Initial);
        assert_eq!(editor.route_state(&login), Some((RouteState::Open, vec![])));
        assert_eq!(
            editor.route_state(&recovery),
            Some((RouteState::Unknown, vec![&id("recovery-sheet")]))
        );

        editor.set_role(&id("phone"), Role::Excluded);
        assert_eq!(
            editor.route_state(&login),
            Some((RouteState::Closed, vec![&id("phone")]))
        );
    }

    #[test]
    fn losses_follow_the_scenario_and_circles_follow_the_map() {
        let mut editor = example();
        editor.set_role(&id("password-store"), Role::Initial);
        editor.set_role(&id("phone"), Role::Initial);
        assert_eq!(
            editor.losses(),
            [
                (id("password-store"), vec![id("email"), id("bank")]),
                (id("phone"), vec![id("email"), id("bank")]),
            ]
        );
        editor.set_role(&id("recovery-sheet"), Role::Initial);
        assert_eq!(editor.lost_with(&id("phone")), [id("bank")]);
        assert_eq!(editor.circular(), []);

        // The sheet can only be had again through the email it recovers.
        editor
            .add_route("sheet-reset", "recovery-sheet", &[id("email")], "Test")
            .expect("test route must be added");
        let circular: Vec<&str> = editor
            .circular()
            .iter()
            .map(|c| c.route().as_str())
            .collect();
        assert_eq!(circular, ["email-recovery"]);
        assert!(editor.undo());
        assert_eq!(editor.circular(), []);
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
    fn undo_and_redo_walk_through_the_changes() {
        let mut editor = example();
        let before = to_json(editor.map()).expect("map must serialize");
        assert!(!editor.can_redo());
        editor
            .rename(&id("bank"), "Test renamed bank")
            .expect("rename must work");
        let after = to_json(editor.map()).expect("map must serialize");

        assert!(editor.undo());
        assert_eq!(to_json(editor.map()).expect("map must serialize"), before);
        assert!(editor.can_redo());
        assert!(editor.redo());
        assert_eq!(to_json(editor.map()).expect("map must serialize"), after);
        assert!(!editor.redo(), "nothing left to redo");

        // A new change after an undo forgets what was undone.
        assert!(editor.undo());
        editor
            .add_resource("tablet", "Test tablet")
            .expect("add must work");
        assert!(!editor.can_redo());
    }

    #[test]
    fn undoing_back_to_the_saved_map_clears_the_changed_flag() {
        let mut editor = example();
        editor.mark_saved();
        editor
            .rename(&id("bank"), "Test renamed bank")
            .expect("rename must work");
        assert!(editor.changed());
        editor.undo();
        assert!(!editor.changed(), "the map is the saved one again");
        editor.redo();
        assert!(editor.changed());
    }

    #[test]
    fn a_new_or_opened_map_starts_with_no_history() {
        let mut editor = example();
        assert!(editor.can_undo());
        editor.replace_map(opsecmap::DependencyMap::new(), &Scenario::default());
        assert!(!editor.can_undo());
        assert!(!editor.undo());
    }

    #[test]
    fn undo_keeps_at_most_the_last_hundred_changes() {
        let mut editor = Editor::default();
        for n in 0..120 {
            editor
                .add_resource(&format!("r{n}"), "Test resource")
                .expect("add must work");
        }
        let mut undone = 0;
        while editor.undo() {
            undone += 1;
        }
        assert_eq!(undone, 100);
        assert_eq!(editor.map().resources().len(), 20);
    }

    #[test]
    fn undoing_a_removal_brings_back_the_role_but_keeps_later_roles() {
        let mut editor = example();
        editor
            .add_resource("tablet", "Test tablet")
            .expect("add must work");
        editor.set_role(&id("tablet"), Role::Initial);
        editor
            .remove_resource(&id("tablet"))
            .expect("remove must work");
        editor.set_role(&id("email"), Role::Excluded);

        assert!(editor.undo());
        assert_eq!(editor.role(&id("tablet")), Role::Initial);
        assert_eq!(
            editor.role(&id("email")),
            Role::Excluded,
            "set after the removal"
        );
        assert!(editor.redo());
        assert_eq!(editor.role(&id("email")), Role::Excluded);
        assert!(editor.map().find(&id("tablet")).is_none());
    }

    #[test]
    fn a_failed_edit_is_not_an_undo_step() {
        let mut editor = example();
        let steps = {
            let mut copy = example();
            let mut n = 0;
            while copy.undo() {
                n += 1;
            }
            n
        };
        assert!(editor.add_resource("email", "Test duplicate").is_err());
        let mut n = 0;
        while editor.undo() {
            n += 1;
        }
        assert_eq!(n, steps);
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
    fn the_scenario_is_a_change_to_save_and_undo_leaves_it() {
        let mut editor = example();
        editor.mark_saved();
        editor.set_role(&id("phone"), Role::Excluded);
        assert!(editor.changed());
        editor.set_role(&id("phone"), Role::NotAssumed);
        assert!(!editor.changed(), "as saved again");
        editor.set_role(&id("phone"), Role::Initial);
        editor.mark_saved();
        assert!(!editor.changed());
        editor.undo();
        assert_eq!(editor.role(&id("phone")), Role::Initial);
    }

    #[test]
    fn things_kept_together_are_lost_together() {
        let mut editor = example();
        let bag = [id("phone"), id("recovery-sheet")];
        assert!(editor.add_group(" ", &bag).is_err());
        editor.add_group("Bag", &bag).expect("fits");
        assert!(editor.add_group("Bag", &bag).is_err(), "the name is taken");
        assert_eq!(editor.group_losses(), [], "nothing to lose yet");

        for have in ["phone", "recovery-sheet", "password-store"] {
            editor.set_role(&id(have), Role::Initial);
        }
        // Either alone leaves the email open: together they take it.
        assert_eq!(editor.lost_with(&id("recovery-sheet")), []);
        assert_eq!(
            editor.group_losses(),
            [("Bag".to_string(), vec![id("email"), id("bank")])]
        );
        editor.set_roles(&bag, Role::Excluded);
        assert_eq!(editor.status(&id("phone")), ResourceStatus::Excluded);
        assert_eq!(editor.group_losses(), [], "already lost");

        editor.remove_group("Bag").expect("exists");
        editor.undo();
        assert_eq!(editor.map().groups().len(), 1);
    }

    #[test]
    fn replacing_the_map_replaces_the_scenario_and_clears_the_changed_flag() {
        let mut editor = example();
        editor.set_role(&id("phone"), Role::Excluded);
        let map = from_json(&to_json(editor.map()).expect("map must serialize"))
            .expect("map must read back");

        let opened = Scenario::new(vec![id("email")], vec![id("bank")]).expect("valid");
        editor.replace_map(map, &opened);
        assert!(!editor.changed());
        assert_eq!(editor.role(&id("email")), Role::Initial);
        assert_eq!(editor.role(&id("bank")), Role::Excluded);
        assert_eq!(editor.role(&id("phone")), Role::NotAssumed);
        assert_eq!(editor.status(&id("phone")), ResourceStatus::Undetermined);
    }

    #[test]
    fn slugs_keep_letters_and_digits() {
        assert_eq!(slug("Test phone", "x"), "test-phone");
        assert_eq!(slug("  Bank #2 (old) ", "x"), "bank-2-old");
        assert_eq!(slug("Città", "x"), "città");
        assert_eq!(slug("!!!", "resource"), "resource");
    }

    #[test]
    fn created_resources_get_unique_ids_from_their_names() {
        let mut editor = Editor::default();
        let first = editor.create_resource("Test phone").expect("created");
        let second = editor.create_resource("Test phone").expect("created");
        assert_eq!(first.as_str(), "test-phone");
        assert_eq!(second.as_str(), "test-phone-2");
        assert_eq!(
            editor.map().find(&second).map(opsecmap::Resource::label),
            Some("Test phone")
        );
    }

    #[test]
    fn connecting_two_resources_adds_a_route() {
        let mut editor = example();
        let route_count = editor.map().routes().len();
        editor
            .connect(&id("phone"), &id("bank"))
            .expect("connected");
        assert_eq!(editor.map().routes().len(), route_count + 1);
        let route = editor
            .map()
            .find_route(&RouteId::new("phone-to-bank".to_string()).expect("valid"))
            .expect("route added");
        assert_eq!(route.prerequisites(), [id("phone")]);
        assert_eq!(route.label(), "Test phone to Test bank");
        // The same connection again, or a resource to itself, is refused.
        assert!(editor.connect(&id("phone"), &id("bank")).is_err());
        assert!(editor.connect(&id("phone"), &id("phone")).is_err());
        assert_eq!(editor.map().routes().len(), route_count + 1);
        assert!(editor.error().is_some());
    }

    #[test]
    fn prerequisites_are_added_and_removed_in_place() {
        let mut editor = example();
        let route = RouteId::new("email-recovery".to_string()).expect("valid");
        editor
            .add_prerequisite(&route, &id("phone"))
            .expect("added");
        let needs = |editor: &Editor| {
            editor
                .map()
                .find_route(&route)
                .map(|r| r.prerequisites().to_vec())
                .expect("route kept")
        };
        assert_eq!(needs(&editor), [id("recovery-sheet"), id("phone")]);
        assert!(editor.add_prerequisite(&route, &id("phone")).is_err());
        assert!(
            editor.add_prerequisite(&route, &id("email")).is_err(),
            "its own target"
        );
        editor
            .remove_prerequisite(&route, &id("recovery-sheet"))
            .expect("removed");
        assert_eq!(needs(&editor), [id("phone")]);
        assert!(
            editor.remove_prerequisite(&route, &id("phone")).is_err(),
            "the last one"
        );
        assert_eq!(needs(&editor), [id("phone")]);
    }

    #[test]
    fn resources_and_routes_are_renamed_but_keep_their_ids() {
        let mut editor = example();
        editor
            .rename(&id("phone"), "Test old phone")
            .expect("renamed");
        assert_eq!(
            editor
                .map()
                .find(&id("phone"))
                .map(opsecmap::Resource::label),
            Some("Test old phone")
        );
        assert!(editor.rename(&id("phone"), "   ").is_err());
        let route = RouteId::new("email-login".to_string()).expect("valid");
        editor
            .rename_route(&route, "Test sign-in")
            .expect("renamed");
        assert_eq!(
            editor.map().find_route(&route).map(opsecmap::Route::label),
            Some("Test sign-in")
        );
        assert!(editor.rename_route(&route, "").is_err());
        assert!(editor.changed());
    }

    #[test]
    fn templates_add_what_is_missing_and_share_the_rest() {
        let mut editor = Editor::default();
        let email = crate::templates::find("email").expect("template");
        let added = editor.apply_template(email).expect("applied");
        assert_eq!(added, crate::templates::closure(email).len());
        let resources = editor.map().resources().len();
        let routes = editor.map().routes().len();

        // The bank shares the phone number, password manager and ID.
        let bank = crate::templates::find("bank").expect("template");
        assert_eq!(editor.apply_template(bank).expect("applied"), 1);
        assert_eq!(editor.map().resources().len(), resources + 1);
        assert_eq!(editor.map().routes().len(), routes + 2);

        // Again: nothing to add, and the map is unchanged.
        assert!(editor.apply_template(bank).is_err());
        assert_eq!(editor.map().resources().len(), resources + 1);
    }

    #[test]
    fn every_template_applies_to_an_empty_map_and_all_of_them_together() {
        let mut together = Editor::default();
        for template in crate::templates::TEMPLATES {
            let mut alone = Editor::default();
            alone.apply_template(template).expect("applies alone");
            assert!(alone.evaluation().is_some());
            let _ = together.apply_template(template);
        }
        assert_eq!(
            together.map().resources().len(),
            crate::templates::TEMPLATES.len()
        );
        assert!(
            together.error().is_some(),
            "the last ones were already there"
        );
    }

    #[test]
    fn support_opens_only_its_account_and_can_refuse() {
        let mut editor = Editor::default();
        for account in ["bank", "email"] {
            editor.add_resource(account, account).expect("added");
        }
        editor.add_support(&id("bank")).expect("added");
        let open = |editor: &Editor, name: &str| {
            matches!(editor.status(&id(name)), ResourceStatus::AccessibleVia(_))
        };
        assert!(!open(&editor, "bank"), "the ID is not assumed to be there");

        editor.set_role(&id("id-document"), Role::Initial);
        assert!(open(&editor, "bank"));
        assert!(!open(&editor, "email"), "the bank cannot open the email");
        editor.set_role(&id("bank-support"), Role::Excluded);
        assert!(!open(&editor, "bank"), "support refused");

        // The email has its own support, and shares the one ID document.
        let resources = editor.map().resources().len();
        editor.add_support(&id("email")).expect("added");
        assert_eq!(editor.map().resources().len(), resources + 1);
        assert!(open(&editor, "email"));
        assert_eq!(editor.circular(), []);
    }

    #[test]
    fn support_is_added_once_and_undone_at_once() {
        let mut editor = Editor::default();
        editor.add_resource("bank", "Test bank").expect("added");
        editor.add_support(&id("bank")).expect("added");
        assert_eq!(
            editor.label_of(&id("bank-support")),
            "Support for Test bank"
        );
        let (resources, routes) = (editor.map().resources().len(), editor.map().routes().len());
        assert_eq!((resources, routes), (3, 2));
        assert!(editor.add_support(&id("bank")).is_err());
        assert_eq!(editor.map().routes().len(), routes, "nothing added twice");
        editor.undo();
        assert_eq!(editor.map().resources().len(), 1);
        assert!(editor.map().routes().is_empty());

        // An ID document cannot prove who you are to get itself back.
        let mut editor = Editor::default();
        editor
            .add_resource("id-document", "Test ID")
            .expect("added");
        editor.add_support(&id("id-document")).expect("added");
        assert_eq!(editor.circular(), []);
    }

    #[test]
    fn a_template_keeps_a_resource_the_user_renamed() {
        let mut editor = Editor::default();
        editor
            .add_resource("phone", "Test old phone")
            .expect("added");
        let authenticator = crate::templates::find("authenticator").expect("template");
        editor.apply_template(authenticator).expect("applied");
        assert_eq!(
            editor
                .map()
                .find(&id("phone"))
                .map(opsecmap::Resource::label),
            Some("Test old phone")
        );
    }

    #[test]
    fn the_side_form_needs_only_a_name_for_a_resource() {
        let mut editor = Editor::default();
        assert_eq!(editor.resource_id_for("Test phone"), "test-phone");
        editor
            .add_named_resource(" ", " Test phone ")
            .expect("added");
        assert_eq!(editor.label_of(&id("test-phone")), "Test phone");
        assert_eq!(editor.resource_id_for("Test phone"), "test-phone-2");
        editor
            .add_named_resource("old", "Test phone")
            .expect("typed ID kept");
        assert!(editor.map().find(&id("old")).is_some());
        assert!(editor.add_named_resource("", "  ").is_err());
        assert!(editor.error().is_some());
    }

    #[test]
    fn the_side_form_makes_a_route_label_and_id() {
        let mut editor = Editor::default();
        editor.add_named_resource("", "Test email").expect("added");
        editor.add_named_resource("", "Test phone").expect("added");
        editor.add_named_resource("", "Test key").expect("added");
        let (email, needs) = (id("test-email"), [id("test-phone"), id("test-key")]);
        editor
            .add_named_route("", "", Some(&email), &needs)
            .expect("added");
        let route = &editor.map().routes()[0];
        assert_eq!(route.label(), "Test phone + Test key to Test email");
        assert_eq!(route.id().as_str(), "test-phone-test-key-to-test-email");
        editor
            .add_named_route("", "Test login", Some(&email), &needs[..1])
            .expect("added");
        assert!(editor
            .map()
            .routes()
            .iter()
            .any(|r| r.id().as_str() == "test-login"));
        assert!(editor.add_named_route("", "", None, &needs).is_err());
        assert!(editor.add_named_route("", "", Some(&email), &[]).is_err());
    }
}
