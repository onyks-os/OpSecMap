// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Weak points of a map that are easy to miss while everything still works.

use std::collections::HashMap;

use super::evaluation::{BlockedRoute, EvaluationError};
use super::map::DependencyMap;
use super::resource::{Resource, ResourceId};
use super::route::RouteId;
use super::scenario::Scenario;

/// A resource, and the others that stop being accessible with it, in map
/// order.
pub type Loss = (ResourceId, Vec<ResourceId>);

/// The name of a group, and the resources outside it that stop being
/// accessible with it, in map order.
pub type GroupLoss = (String, Vec<ResourceId>);

/// The resources that are accessible in `scenario` and would not be if `lost`
/// were lost too, in map order. `lost` itself is not listed.
///
/// # Errors
///
/// Returns an [`EvaluationError`] when the scenario or `lost` name a resource
/// that is not in the map.
pub fn lost_with(
    map: &DependencyMap,
    scenario: &Scenario,
    lost: &ResourceId,
) -> Result<Vec<ResourceId>, EvaluationError> {
    let graph = Graph::new(map);
    let (start, excluded) = graph.scenario(scenario)?;
    let lost = graph.lost_indices(std::slice::from_ref(lost))?;
    let before = graph.reach(&start, &excluded, &[]);
    Ok(graph.lost(&start, &excluded, &before, &lost))
}

/// For each resource available at the start of `scenario`, in map order, what
/// [`lost_with`] gives: which single loss would cost the most.
///
/// # Errors
///
/// Returns an [`EvaluationError`] when the scenario names a resource that is
/// not in the map.
pub fn losses(map: &DependencyMap, scenario: &Scenario) -> Result<Vec<Loss>, EvaluationError> {
    let graph = Graph::new(map);
    let (start, excluded) = graph.scenario(scenario)?;
    let before = graph.reach(&start, &excluded, &[]);
    Ok((0..start.len())
        .filter(|&resource| start[resource])
        .map(|resource| {
            let id = map.resources()[resource].id().clone();
            (id, graph.lost(&start, &excluded, &before, &[resource]))
        })
        .collect())
}

/// For each [`Group`](super::group::Group) of the map that still has something
/// accessible in `scenario`, in map order, what else stops being accessible if
/// one event takes all of it.
///
/// # Errors
///
/// Returns an [`EvaluationError`] when the scenario names a resource that is
/// not in the map.
pub fn group_losses(
    map: &DependencyMap,
    scenario: &Scenario,
) -> Result<Vec<GroupLoss>, EvaluationError> {
    let graph = Graph::new(map);
    let (start, excluded) = graph.scenario(scenario)?;
    let before = graph.reach(&start, &excluded, &[]);
    let mut found = Vec::new();
    for group in map.groups() {
        let members = graph.lost_indices(group.members())?;
        if members.iter().any(|&member| before[member]) {
            let lost = graph.lost(&start, &excluded, &before, &members);
            found.push((group.name().to_string(), lost));
        }
    }
    Ok(found)
}

/// The routes that go in a circle, in map order: each needs something that,
/// by the routes in the map, only its own target can give back. Such a route
/// looks like a way to recover the target, and is none once access is lost: a
/// recovery email that is itself recovered through the account it recovers.
///
/// Each is given as a [`BlockedRoute`], whose missing prerequisites are those
/// that depend on the target.
///
/// The answer is about the map, not about a scenario: every resource without
/// routes counts as available. A route that could not be used even with the
/// target at hand has another problem, and is not listed.
#[must_use]
pub fn circular_routes(map: &DependencyMap) -> Vec<BlockedRoute> {
    let graph = Graph::new(map);
    let none = vec![false; map.resources().len()];
    let mut start = vec![true; map.resources().len()];
    for route in &graph.routes {
        start[route.target] = false;
    }
    let mut routes_to = vec![Vec::new(); map.resources().len()];
    for (index, route) in graph.routes.iter().enumerate() {
        routes_to[route.target].push(index);
    }

    let mut circular = Vec::new();
    for (target, routes) in routes_to.iter().enumerate() {
        // Most maps have no cycle, and stop here.
        let depending = graph.depending_on(target);
        let needs_one = |route: &usize| graph.routes[*route].needs.iter().any(|&n| depending[n]);
        if !routes.iter().any(needs_one) {
            continue;
        }
        start[target] = true;
        let with = graph.reach(&start, &none, &[]);
        let without = graph.reach(&start, &none, &[target]);
        start[target] = false;
        for &route in routes {
            let needs = &graph.routes[route].needs;
            if needs.iter().all(|&n| with[n]) && needs.iter().any(|&n| !without[n]) {
                let missing = needs.iter().filter(|&&n| !without[n]);
                circular.push((route, missing.map(|&n| graph.id(n).clone()).collect()));
            }
        }
    }
    circular.sort_by_key(|(route, _): &(usize, Vec<ResourceId>)| *route);
    circular
        .into_iter()
        .map(|(route, missing)| {
            let route = &map.routes()[route];
            BlockedRoute::new(route.id().clone(), route.target().clone(), missing)
        })
        .collect()
}

/// A route, with resources as their indices in the map.
struct Step {
    target: usize,
    needs: Vec<usize>,
}

/// The map in numbers, to follow its routes many times: these questions ask
/// what is accessible once per resource. The rule is that of
/// [`Evaluation`](super::evaluation::Evaluation), and the tests compare them.
pub(super) struct Graph<'a> {
    map: &'a DependencyMap,
    index: HashMap<&'a ResourceId, usize>,
    routes: Vec<Step>,
    /// The routes that need each resource.
    needed_by: Vec<Vec<usize>>,
}

impl<'a> Graph<'a> {
    pub(super) fn new(map: &'a DependencyMap) -> Self {
        let ids = map.resources().iter().map(Resource::id);
        let index: HashMap<&ResourceId, usize> = ids.enumerate().map(|(i, id)| (id, i)).collect();
        let mut needed_by = vec![Vec::new(); index.len()];
        let mut routes = Vec::with_capacity(map.routes().len());
        for route in map.routes() {
            let needs: Vec<usize> = route.prerequisites().iter().map(|p| index[p]).collect();
            for &need in &needs {
                needed_by[need].push(routes.len());
            }
            routes.push(Step {
                target: index[route.target()],
                needs,
            });
        }
        Graph {
            map,
            index,
            routes,
            needed_by,
        }
    }

    pub(super) fn id(&self, resource: usize) -> &'a ResourceId {
        self.map.resources()[resource].id()
    }

    /// `id`, or `error` if it is not in the map.
    fn known<'i>(
        &self,
        id: &'i ResourceId,
        error: fn(ResourceId) -> EvaluationError,
    ) -> Result<&'i ResourceId, EvaluationError> {
        if self.index.contains_key(id) {
            Ok(id)
        } else {
            Err(error(id.clone()))
        }
    }

    /// Whether each resource is available at the start, and excluded.
    pub(super) fn scenario(
        &self,
        scenario: &Scenario,
    ) -> Result<(Vec<bool>, Vec<bool>), EvaluationError> {
        let mut start = vec![false; self.index.len()];
        let mut excluded = start.clone();
        for id in scenario.initially_available() {
            start[self.index[self.known(id, EvaluationError::UnknownInitialResource)?]] = true;
        }
        for id in scenario.excluded() {
            excluded[self.index[self.known(id, EvaluationError::UnknownExcludedResource)?]] = true;
        }
        Ok((start, excluded))
    }

    /// The indices of the resources in `lost`.
    pub(super) fn lost_indices(&self, lost: &[ResourceId]) -> Result<Vec<usize>, EvaluationError> {
        lost.iter()
            .map(|id| Ok(self.index[self.known(id, EvaluationError::UnknownExcludedResource)?]))
            .collect()
    }

    /// The routes to `target` that need only what is `accessible`, in map order.
    pub(super) fn open_routes_to<'s>(
        &'s self,
        target: &ResourceId,
        accessible: &'s [bool],
    ) -> impl Iterator<Item = &'a RouteId> + 's {
        let target = self.index.get(target).copied();
        let routes = self.routes.iter().zip(self.map.routes());
        routes
            .filter(move |(step, _)| Some(step.target) == target)
            .filter(|(step, _)| step.needs.iter().all(|&need| accessible[need]))
            .map(|(_, route)| route.id())
    }

    /// Whether each resource has a route that could be taken with what was
    /// accessible `before`, and cannot with what is `left`.
    pub(super) fn targets_closed(&self, before: &[bool], left: &[bool]) -> Vec<bool> {
        let mut closed = vec![false; before.len()];
        for step in &self.routes {
            let open = |accessible: &[bool]| step.needs.iter().all(|&need| accessible[need]);
            closed[step.target] |= open(before) && !open(left);
        }
        closed
    }

    /// Whether each resource is accessible from `start`, with `lost` excluded
    /// too. Each route waits for its prerequisites and is taken once, when the
    /// last one arrives.
    pub(super) fn reach(&self, start: &[bool], excluded: &[bool], lost: &[usize]) -> Vec<bool> {
        let shut = |resource: usize| excluded[resource] || lost.contains(&resource);
        let mut accessible = vec![false; start.len()];
        let mut waiting: Vec<usize> = self.routes.iter().map(|route| route.needs.len()).collect();
        let mut next: Vec<usize> = (0..start.len()).filter(|&r| start[r] && !shut(r)).collect();
        for &resource in &next {
            accessible[resource] = true;
        }
        while let Some(resource) = next.pop() {
            for &route in &self.needed_by[resource] {
                waiting[route] -= 1;
                let target = self.routes[route].target;
                if waiting[route] == 0 && !accessible[target] && !shut(target) {
                    accessible[target] = true;
                    next.push(target);
                }
            }
        }
        accessible
    }

    /// What is in `before` and not accessible any more without `lost`.
    fn lost(
        &self,
        start: &[bool],
        excluded: &[bool],
        before: &[bool],
        lost: &[usize],
    ) -> Vec<ResourceId> {
        let after = self.reach(start, excluded, lost);
        (0..before.len())
            .filter(|&r| !lost.contains(&r) && before[r] && !after[r])
            .map(|r| self.id(r).clone())
            .collect()
    }

    /// `target` and every resource that some chain of routes reaches from it.
    fn depending_on(&self, target: usize) -> Vec<bool> {
        let mut found = vec![false; self.index.len()];
        found[target] = true;
        let mut next = vec![target];
        while let Some(resource) = next.pop() {
            for &route in &self.needed_by[resource] {
                let reached = self.routes[route].target;
                if !found[reached] {
                    found[reached] = true;
                    next.push(reached);
                }
            }
        }
        found
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use crate::model::random::{accessible, any_routes, id, map_of, with_role, NAMES};
    use crate::model::{create_resource, Route, RouteId};
    use proptest::prelude::*;

    /// Builds a map from resource IDs and `(route, target, prerequisites)`.
    fn map(resources: &[&str], routes: &[(&str, &str, &[&str])]) -> DependencyMap {
        let mut map = DependencyMap::new();
        for name in resources {
            let resource = create_resource((*name).to_string(), format!("Test {name}"));
            map.insert(resource.expect("valid")).expect("distinct");
        }
        for (name, target, needs) in routes {
            let route = Route::new(
                RouteId::new((*name).to_string()).expect("valid ID"),
                format!("Test {name}"),
                id(target),
                needs.iter().map(|n| id(n)).collect(),
            );
            map.insert_route(route.expect("valid")).expect("fits");
        }
        map
    }

    fn found(map: &DependencyMap) -> Vec<(String, Vec<String>)> {
        circular_routes(map)
            .iter()
            .map(|r| {
                let missing = r.missing().iter().map(|m| m.as_str().to_string());
                (r.route().as_str().to_string(), missing.collect())
            })
            .collect()
    }

    fn lost(map: &DependencyMap, initial: &[&str], excluded: &[&str], what: &str) -> Vec<String> {
        let ids = |names: &[&str]| names.iter().map(|n| id(n)).collect();
        let scenario = Scenario::new(ids(initial), ids(excluded)).expect("valid scenario");
        lost_with(map, &scenario, &id(what))
            .expect("known IDs")
            .iter()
            .map(|r| r.as_str().to_string())
            .collect()
    }

    /// The phone holds both the authenticator and the email app.
    fn phone_holds_everything() -> DependencyMap {
        map(
            &["password", "phone", "authenticator", "codes", "email"],
            &[
                ("open", "authenticator", &["phone"]),
                ("app", "email", &["phone"]),
                ("login", "email", &["password", "authenticator"]),
                ("backup", "email", &["codes"]),
            ],
        )
    }

    #[test]
    fn losing_the_phone_that_holds_everything_loses_the_email() {
        let map = phone_holds_everything();
        assert_eq!(
            lost(&map, &["password", "phone"], &[], "phone"),
            ["authenticator", "email"]
        );
        assert_eq!(
            lost(&map, &["password", "phone", "codes"], &[], "phone"),
            ["authenticator"],
            "the printed codes still open the email"
        );
        assert_eq!(lost(&map, &["password", "phone"], &[], "password"), [""; 0]);
    }

    #[test]
    fn what_is_lost_already_costs_nothing_more() {
        let map = phone_holds_everything();
        assert_eq!(lost(&map, &["password"], &["phone"], "phone"), [""; 0]);
    }

    #[test]
    fn losing_a_resource_outside_the_map_is_an_error() {
        let scenario = Scenario::new(vec![], vec![]).expect("valid scenario");
        assert!(lost_with(&phone_holds_everything(), &scenario, &id("missing")).is_err());
    }

    #[test]
    fn a_recovery_email_recovered_by_the_account_itself_is_circular() {
        let resources = ["password", "phone", "email", "recovery-email"];
        let routes: [(&str, &str, &[&str]); 3] = [
            ("login", "email", &["password", "phone"]),
            ("reset", "email", &["recovery-email"]),
            ("recovery-reset", "recovery-email", &["email"]),
        ];
        // The other way round is fine: the login still opens the email.
        assert_eq!(
            found(&map(&resources, &routes)),
            [("reset".to_string(), vec!["recovery-email".to_string()])]
        );

        // Its own password makes the recovery email independent.
        let mut more = routes.to_vec();
        more.push(("recovery-login", "recovery-email", &["password"]));
        assert_eq!(found(&map(&resources, &more)), []);
    }

    #[test]
    fn a_longer_circle_and_a_route_that_needs_its_target_are_found() {
        let map = map(
            &["a", "b", "c", "key"],
            &[
                ("ab", "b", &["a"]),
                ("bc", "c", &["b"]),
                ("ca", "a", &["c", "key"]),
                ("key-a", "a", &["key"]),
                ("self", "c", &["c"]),
            ],
        );
        assert_eq!(
            found(&map),
            [
                ("ca".to_string(), vec!["c".to_string()]),
                ("self".to_string(), vec!["c".to_string()])
            ]
        );
    }

    #[test]
    fn a_map_without_circles_has_none() {
        assert_eq!(circular_routes(&phone_holds_everything()), []);
        assert_eq!(circular_routes(&DependencyMap::new()), []);
    }

    proptest! {
        /// Taking the circular routes away never costs access to anything, in
        /// any scenario that starts from resources without routes.
        #[test]
        fn a_circular_route_never_opens_its_target(
            routes in any_routes(),
            start in proptest::collection::btree_set(0..NAMES.len(), 0..=7),
        ) {
            let full = map_of(&routes, &[]);
            let circular: Vec<String> = found(&full).into_iter().map(|(route, _)| route).collect();
            let reduced = map_of(&routes, &circular);
            let initial: Vec<ResourceId> = start
                .iter()
                .filter(|&&i| routes.iter().all(|(target, _)| *target != i))
                .map(|&i| id(NAMES[i]))
                .collect();
            prop_assert_eq!(accessible(&full, &initial, &[]), accessible(&reduced, &initial, &[]));
        }

        /// The losses are what the evaluator itself says before and after.
        #[test]
        fn losses_agree_with_the_evaluator(
            routes in any_routes(),
            roles in proptest::collection::vec(0..3_u8, NAMES.len()),
        ) {
            let map = map_of(&routes, &[]);
            let (initial, excluded) = (with_role(&roles, 1), with_role(&roles, 2));
            let scenario = Scenario::new(initial.clone(), excluded.clone()).expect("valid");
            let before = accessible(&map, &initial, &excluded);
            let mut all = Vec::new();
            for lost in NAMES.map(id) {
                let kept: Vec<_> = initial.iter().filter(|i| **i != lost).cloned().collect();
                let mut more = excluded.clone();
                if !more.contains(&lost) {
                    more.push(lost.clone());
                }
                let after = accessible(&map, &kept, &more);
                let expected: Vec<ResourceId> = (0..NAMES.len())
                    .filter(|&i| before[i] && !after[i] && id(NAMES[i]) != lost)
                    .map(|i| id(NAMES[i]))
                    .collect();
                prop_assert_eq!(&lost_with(&map, &scenario, &lost).expect("known"), &expected);
                if initial.contains(&lost) {
                    all.push((lost, expected));
                }
            }
            prop_assert_eq!(losses(&map, &scenario).expect("known"), all);
        }
    }
}
