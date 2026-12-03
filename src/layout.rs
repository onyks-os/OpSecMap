// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Graph layout of a dependency map.
//!
//! A route has several prerequisites, all needed together, and one target, so
//! it is drawn as a node of its own: the graph has a node for every resource
//! and every route, an edge from each prerequisite to its route, and an edge
//! from each route to its target. Two edges into one route are needed
//! together; two routes into one resource are alternatives.
//!
//! The layout computes integer layers and positions, not pixels, so every
//! frontend draws the same graph and it can be tested without a window.

use std::collections::HashMap;
use std::collections::VecDeque;

use crate::DependencyMap;
use crate::ResourceId;
use crate::RouteId;

/// A node of the layout graph: a resource or a route of the map.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// A resource, such as an account or a device.
    Resource(ResourceId),
    /// A route, between its prerequisites and its target.
    Route(RouteId),
}

/// An edge of the layout graph, always in the direction of the map: from a
/// prerequisite to its route, or from a route to its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The prerequisite, or the route.
    pub from: Node,
    /// The route, or the target.
    pub to: Node,
    /// The edge closes a cycle, so the layout places `to` before `from`; a
    /// frontend draws it pointing back up, still from `from` to `to`.
    pub reversed: bool,
}

/// A node with its place in the layout: a row and a column, counted from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedNode {
    /// The resource or route.
    pub node: Node,
    /// The row: every edge that is not reversed goes to a higher layer.
    pub layer: usize,
    /// The column within the layer, from 0 with no gaps.
    pub position: usize,
}

/// The layout of a whole map, as computed by [`layout`].
///
/// Every node of the map appears once, and no two nodes share a layer and a
/// position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Every node of the map, in map order.
    nodes: Vec<PlacedNode>,
    /// Every edge of the map, with the reversed ones marked.
    edges: Vec<Edge>,
}

/// Every resource of the map in map order, then every route in map order.
fn nodes(map: &DependencyMap) -> Vec<Node> {
    let mut nodes = Vec::new();
    for resource in map.resources() {
        let node = Node::Resource(resource.id().clone());
        nodes.push(node);
    }
    for route in map.routes() {
        let node = Node::Route(route.id().clone());
        nodes.push(node);
    }
    nodes
}

/// For each route in map order, an edge from each prerequisite to the route,
/// then one from the route to its target. No edge is reversed yet.
fn edges(map: &DependencyMap) -> Vec<Edge> {
    let mut edges = Vec::new();
    for r in map.routes() {
        let to = Node::Route(r.id().clone());
        for p in r.prerequisites() {
            let from = Node::Resource(p.clone());
            let edge = Edge {
                from,
                to: to.clone(),
                reversed: false,
            };
            edges.push(edge);
        }
        let edge = Edge {
            from: Node::Route(r.id().clone()),
            to: Node::Resource(r.target().clone()),
            reversed: false,
        };
        edges.push(edge);
    }
    edges
}

/// Orders the nodes so that every edge goes forward, reversing the edges that
/// close a cycle.
///
/// Kahn's algorithm: a node enters the queue once no edge comes into it from a
/// node still waiting. When the queue empties before every node is placed, the
/// rest are on cycles: the first of them in `nodes` order is freed by
/// reversing its incoming edges from waiting nodes. A reversed edge counts as
/// going from `to` to `from`. Choosing in `nodes` order makes the result the
/// same on every run for the same map.
///
/// Each placed node scans every edge, so the cost is nodes × edges: well
/// within a map file's 1 MiB limit.
fn topological_order(nodes: &[Node], edges: &mut [Edge]) -> Vec<Node> {
    // Incoming edges from nodes not yet placed. Keys borrow from `nodes`, not
    // `edges`, so the edges can be reversed while the counts are alive.
    let mut count = HashMap::<&Node, usize>::new();
    for node in nodes {
        count.insert(node, 0);
    }
    for edge in edges.iter() {
        if let Some(c) = count.get_mut(&edge.to) {
            *c += 1;
        }
    }
    let mut queue = VecDeque::new();
    for node in nodes {
        if count[node] == 0 {
            queue.push_back(node);
        }
    }
    let mut result = Vec::new();
    loop {
        while let Some(node) = queue.pop_front() {
            result.push(node.clone());
            for edge in edges.iter() {
                let (start, arrival) = if edge.reversed {
                    (&edge.to, &edge.from)
                } else {
                    (&edge.from, &edge.to)
                };
                if start != node {
                    continue;
                }
                if let Some((&key, _)) = count.get_key_value(arrival) {
                    if let Some(c) = count.get_mut(key) {
                        *c -= 1;
                        if *c == 0 {
                            queue.push_back(key);
                        }
                    }
                }
            }
        }
        if result.len() == nodes.len() {
            break;
        }
        // Every node still waiting is on a cycle, or after one: a count of 0
        // now means already placed.
        if let Some(n) = nodes.iter().find(|n| count[*n] > 0) {
            for edge in edges.iter_mut() {
                if edge.reversed || edge.to != *n || count[&edge.from] == 0 {
                    continue;
                }
                edge.reversed = true;
                if let Some(c) = count.get_mut(n) {
                    *c -= 1;
                }
                if let Some(c) = count.get_mut(&edge.from) {
                    *c += 1;
                }
            }
            queue.push_back(n);
        }
    }
    result
}

impl Layout {
    /// Every node with its layer and position, resources then routes, in map
    /// order.
    #[must_use]
    pub fn nodes(&self) -> &[PlacedNode] {
        &self.nodes
    }

    /// Every edge, from each prerequisite to its route and from each route to
    /// its target; [`Edge::reversed`] marks those that point back up.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The number of layers: the highest layer plus one, or 0 for an empty map.
    #[must_use]
    pub fn layer_count(&self) -> usize {
        self.nodes
            .iter()
            .map(|placed| placed.layer + 1)
            .max()
            .unwrap_or(0)
    }
}

/// Places every resource and route of `map` in layers, so that each edge goes
/// down except those that close a cycle.
///
/// The steps are the graph, a topological order that reverses the edges
/// closing a cycle, the layers, and finally the positions: within a layer,
/// nodes take columns 0, 1, 2… in map order. The same map always gives the
/// same layout.
#[must_use]
pub fn layout(map: &DependencyMap) -> Layout {
    let all = nodes(map);
    let mut edges = edges(map);
    let order = topological_order(&all, &mut edges);
    let layers = assign_layers(&order, &edges);
    let mut placed_nodes = Vec::new();
    // The first free position of each layer.
    let mut next = HashMap::new();
    for node in all {
        let layer = layers[&node];
        let counter = next.entry(layer).or_insert(0);
        let position = *counter;
        *counter += 1;
        let placed_node = PlacedNode {
            node,
            layer,
            position,
        };
        placed_nodes.push(placed_node);
    }
    Layout {
        nodes: placed_nodes,
        edges,
    }
}

/// Gives each node of `order` a layer: 0 without predecessors, otherwise one
/// more than its highest predecessor.
///
/// The predecessor along a normal edge is `from`, along a reversed one `to`.
/// `order` must be topological for `edges`, so every predecessor already has
/// its layer when a node is reached.
fn assign_layers(order: &[Node], edges: &[Edge]) -> HashMap<Node, usize> {
    let mut map = HashMap::new();
    for node in order {
        let mut layer = 0;
        for edge in edges {
            let predecessor = if !edge.reversed && edge.to == *node {
                &edge.from
            } else if edge.reversed && edge.from == *node {
                &edge.to
            } else {
                continue;
            };
            if let Some(&s) = map.get(predecessor) {
                layer = layer.max(s + 1);
            }
        }
        map.insert(node.clone(), layer);
    }
    map
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{edges, layout, nodes, topological_order, Edge, Layout, Node, PlacedNode};
    use crate::{create_resource, DependencyMap, ResourceId, Route, RouteId};
    use proptest::prelude::*;
    use std::collections::{HashMap, HashSet};

    fn resource(id: &str) -> Node {
        Node::Resource(ResourceId::new(id.to_string()).expect("test ID must be valid"))
    }

    fn route(id: &str) -> Node {
        Node::Route(RouteId::new(id.to_string()).expect("test ID must be valid"))
    }

    /// Builds a map from resource IDs and `(route, target, prerequisites)`.
    fn map(resources: &[&str], routes: &[(&str, &str, &[&str])]) -> DependencyMap {
        let mut map = DependencyMap::new();
        for id in resources {
            let resource = create_resource((*id).to_string(), format!("Test {id}"))
                .expect("test resource must be valid");
            map.insert(resource).expect("test IDs must be distinct");
        }
        for (id, target, prerequisites) in routes {
            let route = Route::new(
                RouteId::new((*id).to_string()).expect("test ID must be valid"),
                format!("Test {id}"),
                ResourceId::new((*target).to_string()).expect("test ID must be valid"),
                prerequisites
                    .iter()
                    .map(|p| ResourceId::new((*p).to_string()).expect("test ID must be valid"))
                    .collect(),
            )
            .expect("test route must be valid");
            map.insert_route(route)
                .expect("test route must fit the map");
        }
        map
    }

    /// Runs `topological_order` on the map's own nodes and edges.
    fn order(map: &DependencyMap) -> (Vec<Node>, Vec<Edge>) {
        let nodes = nodes(map);
        let mut edges = edges(map);
        let order = topological_order(&nodes, &mut edges);
        (order, edges)
    }

    /// Checks that `order` holds every node once and that every edge goes
    /// forward, a reversed one from `to` to `from`.
    fn assert_valid_order(map: &DependencyMap, order: &[Node], edges: &[Edge]) {
        let mut expected = nodes(map);
        let mut sorted = order.to_vec();
        let key = |node: &Node| format!("{node:?}");
        expected.sort_by_key(key);
        sorted.sort_by_key(key);
        assert_eq!(sorted, expected, "every node exactly once");
        let place = |node: &Node| order.iter().position(|n| n == node);
        for edge in edges {
            let (first, second) = if edge.reversed {
                (&edge.to, &edge.from)
            } else {
                (&edge.from, &edge.to)
            };
            assert!(
                place(first) < place(second),
                "edge goes backwards: {edge:?}"
            );
        }
    }

    fn phone_and_email() -> DependencyMap {
        map(
            &["email", "password-store", "phone"],
            &[("email-login", "email", &["password-store", "phone"])],
        )
    }

    #[test]
    fn nodes_list_resources_then_routes_in_map_order() {
        assert_eq!(
            nodes(&phone_and_email()),
            [
                resource("email"),
                resource("password-store"),
                resource("phone"),
                route("email-login")
            ]
        );
    }

    #[test]
    fn edges_go_from_each_prerequisite_to_the_route_then_to_the_target() {
        let edge = |from, to| Edge {
            from,
            to,
            reversed: false,
        };
        assert_eq!(
            edges(&phone_and_email()),
            [
                edge(resource("password-store"), route("email-login")),
                edge(resource("phone"), route("email-login")),
                edge(route("email-login"), resource("email")),
            ]
        );
    }

    #[test]
    fn an_empty_map_gives_an_empty_order() {
        assert_eq!(order(&DependencyMap::new()), (vec![], vec![]));
    }

    #[test]
    fn without_cycles_no_edge_is_reversed_and_ties_keep_map_order() {
        let map = phone_and_email();
        let (order, edges) = order(&map);

        assert_valid_order(&map, &order, &edges);
        assert!(edges.iter().all(|edge| !edge.reversed));
        assert_eq!(
            order,
            [
                resource("password-store"),
                resource("phone"),
                route("email-login"),
                resource("email")
            ]
        );
    }

    #[test]
    fn a_cycle_is_broken_by_reversing_one_edge() {
        // phone -> [sms-login] -> email -> [email-reset] -> phone
        let map = map(
            &["phone", "email"],
            &[
                ("sms-login", "email", &["phone"]),
                ("email-reset", "phone", &["email"]),
            ],
        );
        let (order, edges) = order(&map);

        assert_valid_order(&map, &order, &edges);
        assert_eq!(
            order,
            [
                resource("phone"),
                route("sms-login"),
                resource("email"),
                route("email-reset")
            ]
        );
        let reversed: Vec<&Edge> = edges.iter().filter(|edge| edge.reversed).collect();
        assert_eq!(
            reversed,
            [&Edge {
                from: route("email-reset"),
                to: resource("phone"),
                reversed: true
            }]
        );
    }

    #[test]
    fn a_node_after_a_cycle_waits_for_the_cycle() {
        // A cycle between a and b, and c that needs b.
        let map = map(
            &["a", "b", "c"],
            &[
                ("ab", "b", &["a"]),
                ("ba", "a", &["b"]),
                ("bc", "c", &["b"]),
            ],
        );
        let (order, edges) = order(&map);

        assert_valid_order(&map, &order, &edges);
        assert_eq!(edges.iter().filter(|edge| edge.reversed).count(), 1);
    }

    /// A map of up to 8 resources and 12 routes, with any targets and
    /// prerequisites: cycles, alternatives and isolated resources included.
    fn any_map() -> impl Strategy<Value = DependencyMap> {
        (1usize..=8).prop_flat_map(|count| {
            proptest::collection::vec(
                (0..count, proptest::collection::btree_set(0..count, 1..=3)),
                0..12,
            )
            .prop_map(move |routes| {
                let names: Vec<String> = (0..count).map(|i| format!("r{i}")).collect();
                let resources: Vec<&str> = names.iter().map(String::as_str).collect();
                let route_names: Vec<String> = (0..routes.len()).map(|i| format!("p{i}")).collect();
                let prerequisites: Vec<Vec<&str>> = routes
                    .iter()
                    .map(|(_, set)| set.iter().map(|&i| names[i].as_str()).collect())
                    .collect();
                let routes: Vec<(&str, &str, &[&str])> = routes
                    .iter()
                    .enumerate()
                    .map(|(i, (target, _))| {
                        (
                            route_names[i].as_str(),
                            names[*target].as_str(),
                            &prerequisites[i][..],
                        )
                    })
                    .collect();
                map(&resources, &routes)
            })
        })
    }

    /// Checks the layout's invariants: every node of the map once, in map
    /// order; every layer's positions 0, 1, 2… without gaps; every edge going
    /// down, a reversed one from `to` up to `from`; the layer count.
    fn assert_valid_layout(map: &DependencyMap, layout: &Layout) {
        let placed: Vec<Node> = layout.nodes().iter().map(|p| p.node.clone()).collect();
        assert_eq!(placed, nodes(map), "every node once, in map order");

        let mut per_layer: HashMap<usize, Vec<usize>> = HashMap::new();
        for p in layout.nodes() {
            per_layer.entry(p.layer).or_default().push(p.position);
        }
        for (layer, positions) in &per_layer {
            let expected: Vec<usize> = (0..positions.len()).collect();
            assert_eq!(positions, &expected, "positions of layer {layer}");
        }
        let layers: HashSet<usize> = per_layer.keys().copied().collect();
        assert_eq!(
            layers,
            (0..layout.layer_count()).collect(),
            "no empty layer"
        );

        let layer_of: HashMap<&Node, usize> =
            layout.nodes().iter().map(|p| (&p.node, p.layer)).collect();
        assert_eq!(layout.edges().len(), edges(map).len());
        for edge in layout.edges() {
            let (upper, lower) = if edge.reversed {
                (&edge.to, &edge.from)
            } else {
                (&edge.from, &edge.to)
            };
            assert!(layer_of[upper] < layer_of[lower], "edge goes up: {edge:?}");
        }
    }

    fn placed(node: Node, layer: usize, position: usize) -> PlacedNode {
        PlacedNode {
            node,
            layer,
            position,
        }
    }

    #[test]
    fn layout_puts_nodes_in_layers_and_columns() {
        let map = phone_and_email();
        let layout = layout(&map);

        assert_valid_layout(&map, &layout);
        assert_eq!(
            layout.nodes(),
            [
                placed(resource("email"), 2, 0),
                placed(resource("password-store"), 0, 0),
                placed(resource("phone"), 0, 1),
                placed(route("email-login"), 1, 0),
            ]
        );
        assert_eq!(layout.layer_count(), 3);
    }

    #[test]
    fn an_empty_map_has_no_layers() {
        let layout = layout(&DependencyMap::new());

        assert_eq!(layout.nodes(), []);
        assert_eq!(layout.edges(), []);
        assert_eq!(layout.layer_count(), 0);
    }

    #[test]
    fn a_cycle_is_laid_out_in_layers_with_its_reversed_edge_going_up() {
        let map = map(
            &["phone", "email"],
            &[
                ("sms-login", "email", &["phone"]),
                ("email-reset", "phone", &["email"]),
            ],
        );
        let layout = layout(&map);

        assert_valid_layout(&map, &layout);
        assert_eq!(
            layout.nodes(),
            [
                placed(resource("phone"), 0, 0),
                placed(resource("email"), 2, 0),
                placed(route("sms-login"), 1, 0),
                placed(route("email-reset"), 3, 0),
            ]
        );
    }

    #[test]
    fn a_resource_without_routes_stays_in_the_first_layer() {
        let map = map(&["phone", "laptop"], &[]);
        let layout = layout(&map);

        assert_valid_layout(&map, &layout);
        assert_eq!(layout.layer_count(), 1);
    }

    proptest! {
        #[test]
        fn any_map_gets_a_valid_and_repeatable_layout(map in any_map()) {
            let first = layout(&map);
            assert_valid_layout(&map, &first);
            prop_assert_eq!(layout(&map), first);
        }

        #[test]
        fn any_map_gets_a_valid_and_repeatable_order(map in any_map()) {
            let (first, edges) = order(&map);
            assert_valid_order(&map, &first, &edges);
            prop_assert_eq!(order(&map), (first, edges));
        }
    }
}
