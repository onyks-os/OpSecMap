// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! What to do after a loss, in order.

use std::collections::{HashMap, HashSet};

use super::evaluation::{AccessOrigin, Evaluation, EvaluationError};
use super::map::DependencyMap;
use super::resource::ResourceId;
use super::route::{Route, RouteId};
use super::scenario::Scenario;
use super::weakness::Graph;

/// One thing to do: take `route` to get into `resource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryStep {
    /// The resource this step opens.
    pub resource: ResourceId,
    /// The route to take. What it needs is available at the start, or opened
    /// by an earlier step.
    pub route: RouteId,
    /// Other routes to the same resource, in map order, that work too and do
    /// not depend on the resource itself: what to try if `route` fails.
    pub others: Vec<RouteId>,
}

/// How to get back in after a loss. See [`recovery_plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    /// What to do, in an order that works.
    pub steps: Vec<RecoveryStep>,
    /// What was accessible before and has no way back in on this map, in map
    /// order. The things lost are not listed.
    pub unreachable: Vec<ResourceId>,
}

/// How to get back into everything that losing all of `lost` in `scenario`
/// closes a way into.
///
/// A resource whose routes all work as before is not listed, unless a step
/// needs it. Both lists are empty when the loss closes no route.
///
/// # Errors
///
/// Returns an [`EvaluationError`] when the scenario or `lost` name a resource
/// that is not in the map.
pub fn recovery_plan(
    map: &DependencyMap,
    scenario: &Scenario,
    lost: &[ResourceId],
) -> Result<RecoveryPlan, EvaluationError> {
    let graph = Graph::new(map);
    let (start, excluded) = graph.scenario(scenario)?;
    let taken = graph.lost_indices(lost)?;
    let before = graph.reach(&start, &excluded, &[]);

    let after = Evaluation::evaluate(map, &scenario.losing(lost))?;
    let opened: HashMap<&ResourceId, &RouteId> = map
        .resources()
        .iter()
        .filter_map(
            |resource| match after.evidence_for(resource.id())?.origin() {
                AccessOrigin::Derived { route } => Some((resource.id(), route)),
                AccessOrigin::Initial => None,
            },
        )
        .collect();

    // What the loss closes a way into, then back to what is at hand.
    let left = graph.reach(&start, &excluded, &taken);
    let affected = graph.targets_closed(&before, &left);
    let (back, gone): (Vec<usize>, Vec<usize>) = (0..before.len())
        .filter(|&r| affected[r] && before[r] && !taken.contains(&r))
        .partition(|&r| left[r]);
    let mut next: Vec<&ResourceId> = back.into_iter().map(|r| graph.id(r)).collect();
    let mut wanted = HashSet::new();
    while let Some(id) = next.pop() {
        let Some(route) = opened.get(id) else {
            continue;
        };
        if wanted.insert(id) {
            next.extend(
                map.find_route(route)
                    .into_iter()
                    .flat_map(Route::prerequisites),
            );
        }
    }

    let steps = after
        .evidence()
        .iter()
        .filter(|evidence| wanted.contains(evidence.resource()))
        .filter_map(|evidence| {
            let resource = evidence.resource();
            let route = opened.get(resource)?;
            let mut without = taken.clone();
            without.extend(graph.lost_indices(std::slice::from_ref(resource)).ok()?);
            let apart = graph.reach(&start, &excluded, &without);
            Some(RecoveryStep {
                resource: resource.clone(),
                route: (*route).clone(),
                others: graph
                    .open_routes_to(resource, &apart)
                    .filter(|other| other != route)
                    .cloned()
                    .collect(),
            })
        })
        .collect();
    Ok(RecoveryPlan {
        steps,
        unreachable: gone.into_iter().map(|r| graph.id(r).clone()).collect(),
    })
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use proptest::prelude::*;

    use super::{recovery_plan, RecoveryPlan};
    use crate::model::random::{accessible, any_routes, id, map_of, with_role, NAMES};
    use crate::model::{
        create_resource, group_losses, DependencyMap, Group, ResourceId, Route, RouteId, Scenario,
    };

    /// Email by password manager and app, by text message or by backup code;
    /// the app lives on the phone, and an ID gives the number back.
    fn example() -> DependencyMap {
        let mut map = DependencyMap::new();
        for name in ["phone", "card", "codes", "master", "number", "app", "email"] {
            let resource = create_resource(name.to_string(), format!("Test {name}"));
            map.insert(resource.expect("valid")).expect("distinct");
        }
        for (route, target, needs) in [
            ("new-sim", "number", &["card"][..]),
            ("open-app", "app", &["phone"]),
            ("sign-in", "email", &["master", "app"]),
            ("by-text", "email", &["number"]),
            ("by-code", "email", &["codes"]),
        ] {
            let route = Route::new(
                RouteId::new(route.to_string()).expect("valid"),
                "Test".to_string(),
                id(target),
                needs.iter().map(|n| id(n)).collect(),
            );
            map.insert_route(route.expect("valid")).expect("fits");
        }
        map
    }

    fn plan(lost: &[&str]) -> RecoveryPlan {
        let start = ["phone", "card", "codes", "master"].map(id).to_vec();
        let scenario = Scenario::new(start, Vec::new()).expect("valid");
        let lost: Vec<ResourceId> = lost.iter().map(|l| id(l)).collect();
        recovery_plan(&example(), &scenario, &lost).expect("known IDs")
    }

    /// `resource: route (others)` for each step.
    fn steps(plan: &RecoveryPlan) -> Vec<String> {
        let line = |step: &super::RecoveryStep| {
            let others: Vec<&str> = step.others.iter().map(RouteId::as_str).collect();
            let (resource, route) = (step.resource.as_str(), step.route.as_str());
            format!("{resource}: {route} ({})", others.join(", "))
        };
        plan.steps.iter().map(line).collect()
    }

    #[test]
    fn the_steps_lead_back_and_name_what_else_works() {
        let phone = plan(&["phone"]);
        assert_eq!(steps(&phone), ["email: by-code (by-text)"]);
        assert_eq!(phone.unreachable, [id("app")]);

        // With the codes gone too, the number must come back first.
        let both = plan(&["phone", "codes"]);
        assert_eq!(steps(&both), ["number: new-sim ()", "email: by-text ()"]);

        // The number is lost, but the email only loses one of its ways.
        let card = plan(&["card"]);
        assert_eq!(steps(&card), ["email: by-code (sign-in)"]);
        assert_eq!(card.unreachable, [id("number")]);
        // Nothing needs the email, so losing it asks for nothing.
        let email = plan(&["email"]);
        assert_eq!((email.steps.len(), email.unreachable.len()), (0, 0));

        let all = plan(&["phone", "codes", "card"]);
        assert_eq!(steps(&all), Vec::<String>::new());
        assert_eq!(all.unreachable, [id("number"), id("app"), id("email")]);
    }

    #[test]
    fn an_unknown_resource_is_refused() {
        let scenario = Scenario::default();
        assert!(recovery_plan(&example(), &scenario, &[id("missing")]).is_err());
    }

    proptest! {
        /// Whoever follows the steps one by one, with what is left, always has
        /// what the next one needs, and gets back into all that can be.
        #[test]
        fn the_steps_can_be_followed(
            routes in any_routes(),
            roles in proptest::collection::vec(0..3_u8, NAMES.len()),
            taken in proptest::collection::btree_set(0..NAMES.len(), 1..=3),
        ) {
            let mut map = map_of(&routes, &[]);
            let (initial, excluded) = (with_role(&roles, 1), with_role(&roles, 2));
            let lost: Vec<ResourceId> = taken.iter().map(|&i| id(NAMES[i])).collect();
            let scenario = Scenario::new(initial.clone(), excluded.clone()).expect("valid");
            let plan = recovery_plan(&map, &scenario, &lost).expect("known IDs");

            let mut gone = excluded.clone();
            gone.extend(lost.iter().filter(|l| !excluded.contains(l)).cloned());
            let left: Vec<ResourceId> =
                initial.iter().filter(|i| !lost.contains(i)).cloned().collect();
            let mut have = left.clone();
            for step in &plan.steps {
                let route = map.find_route(&step.route).expect("in the map");
                prop_assert_eq!(route.target(), &step.resource);
                prop_assert!(route.prerequisites().iter().all(|p| have.contains(p)));
                prop_assert!(!gone.contains(&step.resource) && !have.contains(&step.resource));

                // The others work without the resource they open.
                let kept: Vec<ResourceId> =
                    left.iter().filter(|l| **l != step.resource).cloned().collect();
                let mut without = gone.clone();
                without.push(step.resource.clone());
                let apart = accessible(&map, &kept, &without);
                for other in &step.others {
                    let other = map.find_route(other).expect("in the map");
                    prop_assert!(other.id() != &step.route && other.target() == &step.resource);
                    for need in other.prerequisites() {
                        prop_assert!((0..NAMES.len()).any(|i| apart[i] && id(NAMES[i]) == *need));
                    }
                }
                have.push(step.resource.clone());
            }

            let before = accessible(&map, &initial, &excluded);
            let after = accessible(&map, &left, &gone);
            let expected: Vec<ResourceId> = (0..NAMES.len())
                .filter(|&i| before[i] && !after[i] && !taken.contains(&i))
                .map(|i| id(NAMES[i]))
                .collect();
            prop_assert_eq!(&plan.unreachable, &expected);
            // Whatever loses a way in is back by a step, or listed; and with
            // no way lost there is nothing to do.
            let mut closed = false;
            for (target, needs) in &routes {
                let was_open = before[*target] && needs.iter().all(|&n| before[n]);
                if was_open && !needs.iter().all(|&n| after[n]) && !taken.contains(target) {
                    closed = true;
                    let target = id(NAMES[*target]);
                    prop_assert!(have.contains(&target) || expected.contains(&target));
                }
            }
            prop_assert!(closed || (plan.steps.is_empty() && plan.unreachable.is_empty()));

            // A group of the same things costs the same.
            let had = taken.iter().any(|&i| before[i]);
            let group = Group::new("Bag".to_string(), lost).expect("valid");
            map.insert_group(group).expect("fits");
            let costs = group_losses(&map, &scenario).expect("known IDs");
            if had {
                prop_assert_eq!(costs, vec![("Bag".to_string(), expected)]);
            } else {
                prop_assert_eq!(costs, vec![]);
            }
        }
    }
}
