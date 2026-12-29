// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! What to add to a map so that one loss does not lock anyone out.

use std::cmp::Reverse;

use super::evaluation::EvaluationError;
use super::map::DependencyMap;
use super::resource::ResourceId;
use super::scenario::Scenario;
use super::weakness::{circular_routes, Graph};

/// One thing to do, about the ways into one resource. See [`suggestions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    /// No way into `resource` works in the scenario: add one that does.
    AddWay {
        /// The resource that cannot be reached.
        resource: ResourceId,
        /// What else becomes accessible once `resource` is, in map order.
        opens: Vec<ResourceId>,
    },
    /// Only `through` leads back into `resource`, and going through it needs
    /// `resource` itself: add a way into `through` that does not.
    BreakCircle {
        /// The resource that the circular route claims to recover.
        resource: ResourceId,
        /// What the route needs and only `resource` can give back.
        through: Vec<ResourceId>,
    },
    /// `resource` is accessible, and one loss is enough to change that: add a
    /// way in that works without what is lost.
    AddSpare {
        /// The resource that one loss locks.
        resource: ResourceId,
        /// The resources available at the start each of which, lost alone,
        /// locks it, in map order.
        losing: Vec<ResourceId>,
        /// The names of the groups that lock it only when all of the group is
        /// lost, in map order.
        groups: Vec<String>,
    },
}

/// What to do about the weak points of `map` in `scenario`, the most urgent
/// first: ways into what is locked now, starting from the one that opens the
/// most; then circles; then spares for what one loss would lock.
///
/// Only resources that some route reaches are listed: the others are things to
/// have, not to get into. With nothing available at the start every account
/// would look locked, so only circles are listed.
///
/// # Errors
///
/// Returns an [`EvaluationError`] when the scenario names a resource that is
/// not in the map.
pub fn suggestions(
    map: &DependencyMap,
    scenario: &Scenario,
) -> Result<Vec<Suggestion>, EvaluationError> {
    let graph = Graph::new(map);
    let (start, excluded) = graph.scenario(scenario)?;
    let now = graph.reach(&start, &excluded, &[]);
    let mut has_routes = vec![false; now.len()];
    for route in map.routes() {
        for index in graph.lost_indices(std::slice::from_ref(route.target()))? {
            has_routes[index] = true;
        }
    }
    let nothing_at_start = scenario.initially_available().is_empty();
    let ids = |wanted: &dyn Fn(usize) -> bool| -> Vec<ResourceId> {
        let found = (0..now.len()).filter(|&r| wanted(r));
        found.map(|r| graph.id(r).clone()).collect()
    };

    let mut locked = Vec::new();
    for resource in 0..now.len() {
        if nothing_at_start || !has_routes[resource] || now[resource] || excluded[resource] {
            continue;
        }
        let mut with = start.clone();
        with[resource] = true;
        let then = graph.reach(&with, &excluded, &[]);
        let opens = ids(&|r| r != resource && then[r] && !now[r]);
        locked.push((graph.id(resource).clone(), opens));
    }
    locked.sort_by_key(|(_, opens)| Reverse(opens.len()));
    let mut found: Vec<Suggestion> = locked
        .into_iter()
        .map(|(resource, opens)| Suggestion::AddWay { resource, opens })
        .collect();

    for circle in circular_routes(map) {
        let suggestion = Suggestion::BreakCircle {
            resource: circle.target().clone(),
            through: circle.missing().to_vec(),
        };
        // Two routes can go through the same circle.
        if !found.contains(&suggestion) {
            found.push(suggestion);
        }
    }

    // For each resource, what locks it alone.
    let mut losing = vec![Vec::new(); now.len()];
    for lost in (0..now.len()).filter(|&r| start[r]) {
        let after = graph.reach(&start, &excluded, &[lost]);
        for resource in 0..now.len() {
            if resource != lost && now[resource] && !after[resource] {
                losing[resource].push(lost);
            }
        }
    }
    let mut groups = vec![Vec::new(); now.len()];
    for group in map.groups() {
        let members = graph.lost_indices(group.members())?;
        let after = graph.reach(&start, &excluded, &members);
        for resource in 0..now.len() {
            let already = losing[resource].iter().any(|lost| members.contains(lost));
            if now[resource] && !after[resource] && !already && !members.contains(&resource) {
                groups[resource].push(group.name().to_string());
            }
        }
    }
    let spares = losing.into_iter().zip(groups).enumerate();
    found.extend(
        spares
            .filter(|(r, (losing, groups))| {
                has_routes[*r] && (!losing.is_empty() || !groups.is_empty())
            })
            .map(|(r, (losing, groups))| Suggestion::AddSpare {
                resource: graph.id(r).clone(),
                losing: losing.into_iter().map(|l| graph.id(l).clone()).collect(),
                groups,
            }),
    );
    Ok(found)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use proptest::prelude::*;

    use super::{suggestions, Suggestion};
    use crate::model::random::{accessible, any_routes, id, map_of, with_role, NAMES};
    use crate::model::{
        create_resource, group_losses, lost_with, DependencyMap, Group, ResourceId, Route, RouteId,
        Scenario,
    };

    fn map(resources: &[&str], routes: &[(&str, &[&str])]) -> DependencyMap {
        let mut map = DependencyMap::new();
        for name in resources {
            let resource = create_resource((*name).to_string(), "Test".to_string());
            map.insert(resource.expect("valid")).expect("distinct");
        }
        for (n, (target, needs)) in routes.iter().enumerate() {
            add_route(&mut map, &format!("p{n}"), target, needs);
        }
        map
    }

    fn add_route(map: &mut DependencyMap, name: &str, target: &str, needs: &[&str]) {
        let route = Route::new(
            RouteId::new(name.to_string()).expect("valid"),
            "Test".to_string(),
            id(target),
            needs.iter().map(|n| id(n)).collect(),
        );
        map.insert_route(route.expect("valid")).expect("fits");
    }

    fn having(names: &[&str]) -> Scenario {
        Scenario::new(names.iter().map(|n| id(n)).collect(), Vec::new()).expect("valid")
    }

    /// The phone holds the authenticator and the email app; the bank confirms
    /// by email.
    fn phone_holds_everything() -> DependencyMap {
        map(
            &["phone", "password", "app", "email", "bank"],
            &[
                ("app", &["phone"]),
                ("email", &["phone"]),
                ("email", &["password", "app"]),
                ("bank", &["email"]),
            ],
        )
    }

    #[test]
    fn a_spare_is_asked_for_what_one_loss_locks() {
        let spare = |name: &str| Suggestion::AddSpare {
            resource: id(name),
            losing: vec![id("phone")],
            groups: vec![],
        };
        assert_eq!(
            suggestions(&phone_holds_everything(), &having(&["phone", "password"])),
            Ok(vec![spare("app"), spare("email"), spare("bank")])
        );
    }

    #[test]
    fn the_way_that_opens_the_most_comes_first() {
        let map = phone_holds_everything();
        let lost = Scenario::new(vec![id("password")], vec![id("phone")]).expect("valid");
        let way = |name: &str, opens: &[&str]| Suggestion::AddWay {
            resource: id(name),
            opens: opens.iter().map(|n| id(n)).collect(),
        };
        assert_eq!(
            suggestions(&map, &lost),
            Ok(vec![
                way("app", &["email", "bank"]),
                way("email", &["bank"]),
                way("bank", &[])
            ])
        );
        assert_eq!(suggestions(&map, &Scenario::default()), Ok(vec![]));
    }

    #[test]
    fn a_group_is_named_only_if_no_part_of_it_is_enough() {
        let mut map = map(
            &["phone", "codes", "email"],
            &[("email", &["phone"]), ("email", &["codes"])],
        );
        let have = having(&["phone", "codes"]);
        assert_eq!(suggestions(&map, &have), Ok(vec![]));
        let bag = Group::new("Bag".to_string(), vec![id("phone"), id("codes")]);
        map.insert_group(bag.expect("valid")).expect("fits");
        assert_eq!(
            suggestions(&map, &have),
            Ok(vec![Suggestion::AddSpare {
                resource: id("email"),
                losing: vec![],
                groups: vec!["Bag".to_string()],
            }])
        );
    }

    #[test]
    fn a_circle_asks_for_a_way_into_its_other_side() {
        let map = map(
            &["phone", "email", "recovery"],
            &[
                ("email", &["phone"]),
                ("email", &["recovery"]),
                ("recovery", &["email"]),
            ],
        );
        let circle = Suggestion::BreakCircle {
            resource: id("email"),
            through: vec![id("recovery")],
        };
        // Known even before the scenario says anything.
        assert_eq!(suggestions(&map, &Scenario::default()), Ok(vec![circle]));
    }

    proptest! {
        /// Nothing that one loss locks is missing from the list, and doing
        /// what an entry says removes it and opens what it promised.
        #[test]
        fn every_weak_point_is_listed_and_doing_it_solves_it(
            routes in any_routes(),
            roles in proptest::collection::vec(0..3_u8, NAMES.len()),
            bag in proptest::collection::btree_set(0..NAMES.len(), 1..=3),
        ) {
            let mut map = map_of(&routes, &[]);
            let bag: Vec<ResourceId> = bag.iter().map(|&i| id(NAMES[i])).collect();
            map.insert_group(Group::new("Bag".to_string(), bag.clone()).expect("valid"))
                .expect("fits");
            let (mut initial, excluded) = (with_role(&roles, 1), with_role(&roles, 2));
            prop_assume!(!initial.is_empty());
            let scenario = Scenario::new(initial.clone(), excluded.clone()).expect("valid");
            let found = suggestions(&map, &scenario).expect("known IDs");
            let now = accessible(&map, &initial, &excluded);
            let costs = group_losses(&map, &scenario).expect("known IDs");

            for (i, name) in NAMES.iter().enumerate() {
                let name = id(name);
                let reached = routes.iter().any(|(target, _)| *target == i);
                let locked = found.iter().any(
                    |s| matches!(s, Suggestion::AddWay { resource, .. } if *resource == name),
                );
                prop_assert_eq!(locked, reached && !now[i] && !excluded.contains(&name));

                let expected: Vec<ResourceId> = initial
                    .iter()
                    .filter(|l| lost_with(&map, &scenario, l).expect("known").contains(&name))
                    .cloned()
                    .collect();
                let in_bag = costs.iter().any(|(_, lost)| lost.contains(&name));
                let spare = found.iter().find_map(|s| match s {
                    Suggestion::AddSpare { resource, losing, groups } if *resource == name => {
                        Some((losing.clone(), !groups.is_empty()))
                    }
                    _ => None,
                });
                let only_bag = in_bag && !expected.iter().any(|l| bag.contains(l));
                let weak = reached && (!expected.is_empty() || only_bag);
                prop_assert_eq!(spare, weak.then_some((expected, only_bag)));
            }

            // One more thing at hand, which nothing in the map depends on.
            let spare = create_resource("spare".to_string(), "Test".to_string());
            map.insert(spare.expect("valid")).expect("distinct");
            initial.push(id("spare"));
            let scenario = Scenario::new(initial.clone(), excluded.clone()).expect("valid");
            for suggestion in found {
                let mut fixed = map.clone();
                let (Suggestion::AddWay { resource, .. } | Suggestion::AddSpare { resource, .. }) =
                    &suggestion
                else {
                    continue;
                };
                add_route(&mut fixed, "fix", resource.as_str(), &["spare"]);
                if let Suggestion::AddWay { opens, .. } = &suggestion {
                    let then = accessible(&fixed, &initial, &excluded);
                    let gained: Vec<ResourceId> = (0..NAMES.len())
                        .filter(|&i| then[i] && !now[i] && id(NAMES[i]) != *resource)
                        .map(|i| id(NAMES[i]))
                        .collect();
                    prop_assert_eq!(opens, &gained);
                }
                let left = suggestions(&fixed, &scenario).expect("known IDs");
                for other in left {
                    match other {
                        Suggestion::AddWay { resource: r, .. } => prop_assert!(r != *resource),
                        // Only the new thing itself could be a single point,
                        // and only where it is the one way in.
                        Suggestion::AddSpare { resource: r, losing, .. } if r == *resource => {
                            prop_assert_eq!(losing, vec![id("spare")]);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
