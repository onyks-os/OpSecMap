// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Text rendering of evaluation results. Every function returns text; none prints.

use opsecmap::{
    circular_routes, suggestions, BlockedRoute, DependencyMap, Evaluation, Resource, ResourceId,
    ResourceStatus, Scenario, Suggestion,
};

/// Summarizes the scenario's assumptions, such as
/// `Initial: recovery-sheet; excluded: phone`. An empty list reads `none`.
pub(crate) fn scenario_header(scenario: &Scenario) -> String {
    format!(
        "Initial: {}; excluded: {}",
        id_list(scenario.initially_available()),
        id_list(scenario.excluded())
    )
}

/// Joins IDs with `, `, or returns `none` for an empty list.
fn id_list(ids: &[ResourceId]) -> String {
    if ids.is_empty() {
        return "none".to_string();
    }
    ids.iter()
        .map(ResourceId::as_str)
        .collect::<Vec<&str>>()
        .join(", ")
}

/// Describes one resource with its access status, as decided by
/// [`Evaluation::status`].
pub(crate) fn resource_status_line(
    resource: &Resource,
    evaluation: &Evaluation,
    scenario: &Scenario,
) -> String {
    let id = resource.id();
    let status = match evaluation.status(scenario, id) {
        ResourceStatus::Excluded => "excluded by the scenario".to_string(),
        ResourceStatus::AvailableAtStart => "available at start".to_string(),
        ResourceStatus::AccessibleVia(route) => format!("accessible via {}", route.as_str()),
        ResourceStatus::NotAccessible => {
            "not accessible with the documented procedures".to_string()
        }
        ResourceStatus::Undetermined => {
            "undetermined: documentation incomplete or not declared".to_string()
        }
    };
    format!("{} ({}): {status}", id.as_str(), resource.label())
}

/// Describes a blocked route with the prerequisites it is missing.
pub(crate) fn blocked_route_line(blocked: &BlockedRoute) -> String {
    let missing: Vec<&str> = blocked.missing().iter().map(ResourceId::as_str).collect();
    format!(
        "{} -> {}: missing {}",
        blocked.route().as_str(),
        blocked.target().as_str(),
        missing.join(", ")
    )
}

/// Warns about a route that needs what only its own target can give back.
pub(crate) fn circular_route_line(circular: &BlockedRoute) -> String {
    let missing: Vec<&str> = circular.missing().iter().map(ResourceId::as_str).collect();
    format!(
        "Warning: {} cannot recover {}: it needs {}, which depends on {} itself",
        circular.route().as_str(),
        circular.target().as_str(),
        missing.join(", "),
        circular.target().as_str()
    )
}

/// Says what to add to the map, in one line. A resource is called locked only
/// if its status is: otherwise a way in may just not be written down.
pub(crate) fn suggestion_line(
    suggestion: &Suggestion,
    evaluation: &Evaluation,
    scenario: &Scenario,
) -> String {
    match suggestion {
        Suggestion::AddWay { resource, opens } => {
            let why = match evaluation.status(scenario, resource) {
                ResourceStatus::NotAccessible => ", which is locked now",
                _ => ": no documented route works now",
            };
            let line = format!("To do: add a way into {}{why}", resource.as_str());
            if opens.is_empty() {
                line
            } else {
                format!("{line}; it would also open {}", id_list(opens))
            }
        }
        Suggestion::BreakCircle { resource, through } => format!(
            "To do: add a way into {} that does not need {}",
            id_list(through),
            resource.as_str()
        ),
        Suggestion::AddSpare {
            resource,
            losing,
            groups,
        } => {
            let mut causes: Vec<&str> = losing.iter().map(ResourceId::as_str).collect();
            causes.extend(groups.iter().map(String::as_str));
            format!(
                "To do: add a way into {} that survives losing {}",
                resource.as_str(),
                causes.join(", or losing ")
            )
        }
    }
}

/// Returns one line per map resource, in map order, followed by the blocked
/// routes or `Blocked routes: none`, a warning for each route that goes in a
/// circle, and what to do about the weak points.
pub(crate) fn scenario_report(
    map: &DependencyMap,
    evaluation: &Evaluation,
    scenario: &Scenario,
) -> Vec<String> {
    let mut lines: Vec<String> = map
        .resources()
        .iter()
        .map(|resource| resource_status_line(resource, evaluation, scenario))
        .collect();
    if evaluation.blocked_routes().is_empty() {
        lines.push("Blocked routes: none".to_string());
    } else {
        lines.extend(evaluation.blocked_routes().iter().map(blocked_route_line));
    }
    lines.extend(circular_routes(map).iter().map(circular_route_line));
    // The scenario was evaluated on this map, so its IDs are known.
    let to_do = suggestions(map, scenario).unwrap_or_default();
    lines.extend(
        to_do
            .iter()
            .map(|suggestion| suggestion_line(suggestion, evaluation, scenario)),
    );
    lines
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{scenario_header, scenario_report};
    use opsecmap::{
        create_resource, DependencyMap, DocumentationCoverage, Evaluation, ResourceId, Route,
        RouteId, Scenario,
    };

    fn id(value: &str) -> ResourceId {
        ResourceId::new(value.to_string()).expect("test ID must be valid")
    }

    fn ids(values: &[&str]) -> Vec<ResourceId> {
        values.iter().map(|value| id(value)).collect()
    }

    /// The fictional map used by the demo: two routes to `email`, documented completely.
    fn example_map() -> DependencyMap {
        let mut map = DependencyMap::new();
        for (resource, label) in [
            ("email", "Test email"),
            ("password-store", "Test password manager"),
            ("phone", "Test phone"),
            ("recovery-sheet", "Test recovery sheet"),
        ] {
            let resource = create_resource(resource.to_string(), label.to_string())
                .expect("test resource must be valid");
            map.insert(resource).expect("test IDs must be distinct");
        }
        for (route, target, prerequisites) in [
            ("email-login", "email", &["password-store", "phone"][..]),
            ("email-recovery", "email", &["recovery-sheet"][..]),
        ] {
            let route = Route::new(
                RouteId::new(route.to_string()).expect("test route ID must be valid"),
                route.to_string(),
                id(target),
                ids(prerequisites),
            )
            .expect("test route must be valid");
            map.insert_route(route).expect("test route must fit map");
        }
        map.set_coverage(&id("email"), DocumentationCoverage::Complete)
            .expect("email exists");
        map
    }

    fn report(map: &DependencyMap, initial: &[&str], excluded: &[&str]) -> Vec<String> {
        let scenario = Scenario::new(ids(initial), ids(excluded)).expect("valid scenario");
        let evaluation = Evaluation::evaluate(map, &scenario).expect("scenario IDs exist");
        scenario_report(map, &evaluation, &scenario)
    }

    #[test]
    fn a_route_that_goes_in_a_circle_is_reported_even_while_all_works() {
        let mut map = example_map();
        let route = Route::new(
            RouteId::new("sheet-by-email".to_string()).expect("valid ID"),
            "Test".to_string(),
            id("recovery-sheet"),
            ids(&["email"]),
        );
        map.insert_route(route.expect("valid")).expect("fits");

        let lines = report(&map, &["password-store", "phone"], &[]);
        assert_eq!(
            lines
                .iter()
                .find(|line| line.starts_with("Warning"))
                .map(String::as_str),
            Some(
                "Warning: email-recovery cannot recover email: it needs recovery-sheet, \
                 which depends on email itself"
            )
        );
        assert!(lines.contains(
            &"To do: add a way into recovery-sheet that does not need email".to_string()
        ));
    }

    #[test]
    fn header_lists_both_assumptions_and_names_empty_lists() {
        let both = Scenario::new(ids(&["recovery-sheet", "seed"]), ids(&["phone"]))
            .expect("valid scenario");
        let empty = Scenario::new(Vec::new(), Vec::new()).expect("valid scenario");

        assert_eq!(
            scenario_header(&both),
            "Initial: recovery-sheet, seed; excluded: phone"
        );
        assert_eq!(scenario_header(&empty), "Initial: none; excluded: none");
    }

    #[test]
    fn report_shows_exclusion_initial_derived_and_undetermined_statuses() {
        let lines = report(&example_map(), &["recovery-sheet"], &["phone"]);

        assert_eq!(
            lines,
            [
                "email (Test email): accessible via email-recovery",
                "password-store (Test password manager): undetermined: documentation incomplete or not declared",
                "phone (Test phone): excluded by the scenario",
                "recovery-sheet (Test recovery sheet): available at start",
                "Blocked routes: none",
                "To do: add a way into email that survives losing recovery-sheet",
            ]
        );
    }

    #[test]
    fn report_shows_documented_dead_end_and_blocked_routes() {
        let lines = report(&example_map(), &["password-store"], &[]);

        assert_eq!(
            lines,
            [
                "email (Test email): not accessible with the documented procedures",
                "password-store (Test password manager): available at start",
                "phone (Test phone): undetermined: documentation incomplete or not declared",
                "recovery-sheet (Test recovery sheet): undetermined: documentation incomplete or not declared",
                "email-login -> email: missing phone",
                "email-recovery -> email: missing recovery-sheet",
                "To do: add a way into email, which is locked now",
            ]
        );
    }

    #[test]
    fn incomplete_coverage_is_reported_as_undetermined() {
        let mut map = example_map();
        map.set_coverage(&id("email"), DocumentationCoverage::Incomplete)
            .expect("email exists");

        let lines = report(&map, &["password-store"], &[]);

        assert_eq!(
            lines[0],
            "email (Test email): undetermined: documentation incomplete or not declared"
        );
    }

    #[test]
    fn a_resource_that_may_have_other_routes_is_not_called_locked() {
        let mut map = example_map();
        let email = ResourceId::new("email".to_string()).expect("valid");
        map.set_coverage(&email, DocumentationCoverage::Incomplete)
            .expect("in the map");

        assert_eq!(
            report(&map, &["password-store"], &[])
                .last()
                .map(String::as_str),
            Some("To do: add a way into email: no documented route works now")
        );
    }

    #[test]
    fn accessible_resource_ignores_complete_coverage() {
        let lines = report(&example_map(), &["recovery-sheet"], &[]);

        assert_eq!(
            lines[0],
            "email (Test email): accessible via email-recovery"
        );
    }
}
