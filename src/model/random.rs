// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Small random maps, for the property tests of this module.
#![allow(clippy::expect_used)]

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::{create_resource, DependencyMap, Evaluation, ResourceId, Route, RouteId, Scenario};

pub(super) fn id(value: &str) -> ResourceId {
    ResourceId::new(value.to_string()).expect("test ID must be valid")
}

/// The IDs in `NAMES` whose entry in `roles` is `role`.
pub(super) fn with_role(roles: &[u8], role: u8) -> Vec<ResourceId> {
    let names = NAMES.iter().zip(roles);
    names
        .filter(|(_, r)| **r == role)
        .map(|(name, _)| id(name))
        .collect()
}

pub(super) const NAMES: [&str; 7] = ["r0", "r1", "r2", "r3", "r4", "r5", "r6"];

/// The target and the prerequisites of up to 12 routes between 7
/// resources, cycles included.
pub(super) fn any_routes() -> impl Strategy<Value = Vec<(usize, BTreeSet<usize>)>> {
    let needs = proptest::collection::btree_set(0..NAMES.len(), 1..=3);
    proptest::collection::vec((0..NAMES.len(), needs), 0..12)
}

/// The map of `routes`, named p0, p1…, without those `skipped`.
pub(super) fn map_of(routes: &[(usize, BTreeSet<usize>)], skipped: &[String]) -> DependencyMap {
    let mut result = DependencyMap::new();
    for name in NAMES {
        let resource = create_resource(name.to_string(), "Test".to_string());
        result.insert(resource.expect("valid")).expect("distinct");
    }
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

pub(super) fn accessible(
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
