// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Weak points of a map that are easy to miss while everything still works.

use std::collections::HashMap;

use super::evaluation::{BlockedRoute, EvaluationError};
use super::map::DependencyMap;
use super::resource::{Resource, ResourceId};
use super::scenario::Scenario;

/// A resource, and the others that stop being accessible with it, in map
/// order.
pub type Loss = (ResourceId, Vec<ResourceId>);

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
    let lost = graph.index[graph.known(lost, EvaluationError::UnknownExcludedResource)?];
    let before = graph.reach(&start, &excluded, None);
    Ok(graph.lost(&start, &excluded, &before, lost))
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
    let before = graph.reach(&start, &excluded, None);
    Ok((0..start.len())
        .filter(|&resource| start[resource])
        .map(|resource| {
            let id = map.resources()[resource].id().clone();
            (id, graph.lost(&start, &excluded, &before, resource))
        })
        .collect())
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
        let with = graph.reach(&start, &none, None);
        let without = graph.reach(&start, &none, Some(target));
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
struct Graph<'a> {
    map: &'a DependencyMap,
    index: HashMap<&'a ResourceId, usize>,
    routes: Vec<Step>,
    /// The routes that need each resource.
    needed_by: Vec<Vec<usize>>,
}

impl<'a> Graph<'a> {
    fn new(map: &'a DependencyMap) -> Self {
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

    fn id(&self, resource: usize) -> &'a ResourceId {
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
    fn scenario(&self, scenario: &Scenario) -> Result<(Vec<bool>, Vec<bool>), EvaluationError> {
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

    /// Whether each resource is accessible from `start`, with `lost` excluded
    /// too. Each route waits for its prerequisites and is taken once, when the
    /// last one arrives.
    fn reach(&self, start: &[bool], excluded: &[bool], lost: Option<usize>) -> Vec<bool> {
        let shut = |resource: usize| excluded[resource] || lost == Some(resource);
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
        lost: usize,
    ) -> Vec<ResourceId> {
        let after = self.reach(start, excluded, Some(lost));
        (0..before.len())
            .filter(|&r| r != lost && before[r] && !after[r])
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
    use crate::model::{create_resource, Evaluation, Route, RouteId};
    use proptest::prelude::*;

    fn id(value: &str) -> ResourceId {
        ResourceId::new(value.to_string()).expect("valid ID")
    }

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

    const NAMES: [&str; 7] = ["r0", "r1", "r2", "r3", "r4", "r5", "r6"];

    /// The target and the prerequisites of up to 12 routes between 7
    /// resources, cycles included.
    fn any_routes() -> impl Strategy<Value = Vec<(usize, std::collections::BTreeSet<usize>)>> {
        let needs = proptest::collection::btree_set(0..NAMES.len(), 1..=3);
        proptest::collection::vec((0..NAMES.len(), needs), 0..12)
    }

    /// The map of `routes`, named p0, p1…, without those `skipped`.
    fn map_of(
        routes: &[(usize, std::collections::BTreeSet<usize>)],
        skipped: &[String],
    ) -> DependencyMap {
        let mut result = map(&NAMES, &[]);
        for (i, (target, needs)) in routes.iter().enumerate() {
            let name = format!("p{i}");
            if skipped.contains(&name) {
                continue;
            }
            let route = Route::new(
                RouteId::new(name).expect("valid ID"),
                "Test".to_string(),
                id(NAMES[*target]),
                needs.iter().map(|&n| id(NAMES[n])).collect(),
            );
            result.insert_route(route.expect("valid")).expect("fits");
        }
        result
    }

    fn accessible(
        map: &DependencyMap,
        initial: &[ResourceId],
        excluded: &[ResourceId],
    ) -> Vec<bool> {
        let scenario = Scenario::new(initial.to_vec(), excluded.to_vec()).expect("valid scenario");
        let evaluation = Evaluation::evaluate(map, &scenario).expect("known IDs");
        NAMES
            .iter()
            .map(|n| evaluation.is_accessible(&id(n)))
            .collect()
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
            let with_role = |role| -> Vec<ResourceId> {
                (0..NAMES.len()).filter(|&i| roles[i] == role).map(|i| id(NAMES[i])).collect()
            };
            let (initial, excluded) = (with_role(1), with_role(2));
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
