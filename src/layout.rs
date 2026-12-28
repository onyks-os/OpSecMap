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
    /// The places kept free for the edge in the layers between its two ends,
    /// in order from `from` to `to`, so it can be drawn around the nodes
    /// there. Empty when the ends are in adjacent layers.
    pub via: Vec<Waypoint>,
}

/// A place in a layer that an edge passes through; see [`Edge::via`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waypoint {
    /// The row, as for a node.
    pub layer: usize,
    /// The column, in the same count as the nodes of the layer.
    pub position: usize,
}

/// A node with its place in the layout: a row and a column, counted from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedNode {
    /// The resource or route.
    pub node: Node,
    /// The row: every edge that is not reversed goes to a higher layer.
    pub layer: usize,
    /// The column within the layer. The nodes and the [`Waypoint`]s of a
    /// layer together take the columns from 0 with no gaps.
    pub position: usize,
}

/// The layout of a whole map, as computed by [`layout`].
///
/// Every node of the map appears once, and no two nodes or waypoints share a
/// layer and a position.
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
                via: Vec::new(),
            };
            edges.push(edge);
        }
        let edge = Edge {
            from: Node::Route(r.id().clone()),
            to: Node::Resource(r.target().clone()),
            reversed: false,
            via: Vec::new(),
        };
        edges.push(edge);
    }
    edges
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

/// More places for edges than this, and the layout keeps none: the edges then
/// go straight from end to end. Only a map made to be hostile gets here; the
/// largest map a file can hold could otherwise ask for gigabytes.
const MAX_WAYPOINTS: usize = 50_000;

/// The graph in numbers: a node or an edge is its index in the lists of
/// [`nodes`] and [`edges`], so following an edge compares no text.
struct Graph {
    /// The `from` and `to` of each edge.
    ends: Vec<(usize, usize)>,
    /// Whether each edge closes a cycle and is taken from `to` to `from`.
    reversed: Vec<bool>,
    /// The edges that touch each node, in edge order.
    touching: Vec<Vec<usize>>,
}

impl Graph {
    fn new(nodes: &[Node], edges: &[Edge]) -> Self {
        let index: HashMap<&Node, usize> = nodes.iter().enumerate().map(|(i, n)| (n, i)).collect();
        let ends: Vec<(usize, usize)> = edges
            .iter()
            .map(|edge| (index[&edge.from], index[&edge.to]))
            .collect();
        let mut touching = vec![Vec::new(); nodes.len()];
        for (edge, &(from, to)) in ends.iter().enumerate() {
            touching[from].push(edge);
            touching[to].push(edge);
        }
        Graph {
            reversed: vec![false; ends.len()],
            ends,
            touching,
        }
    }

    /// The upper and the lower end of `edge`.
    fn downward(&self, edge: usize) -> (usize, usize) {
        let (from, to) = self.ends[edge];
        if self.reversed[edge] {
            (to, from)
        } else {
            (from, to)
        }
    }

    /// Orders the nodes so that every edge goes forward, reversing the edges
    /// that close a cycle.
    ///
    /// Kahn's algorithm: a node enters the queue once no edge comes into it
    /// from a node still waiting. When the queue empties before every node is
    /// placed, the rest are on cycles, or after one: the first of them in map
    /// order is freed by reversing its incoming edges from waiting nodes.
    /// Choosing in map order makes the result the same on every run for the
    /// same map.
    fn topological_order(&mut self) -> Vec<usize> {
        // Incoming edges from nodes not yet placed.
        let mut count = vec![0_usize; self.touching.len()];
        for &(_, to) in &self.ends {
            count[to] += 1;
        }
        let mut queue: VecDeque<usize> = (0..count.len()).filter(|&n| count[n] == 0).collect();
        let mut order = Vec::with_capacity(count.len());
        loop {
            while let Some(node) = queue.pop_front() {
                order.push(node);
                for &edge in &self.touching[node] {
                    let (upper, lower) = self.downward(edge);
                    if upper == node {
                        count[lower] -= 1;
                        if count[lower] == 0 {
                            queue.push_back(lower);
                        }
                    }
                }
            }
            // A count of 0 now means already placed.
            let Some(node) = (0..count.len()).find(|&n| count[n] > 0) else {
                return order;
            };
            for &edge in &self.touching[node] {
                let (from, to) = self.ends[edge];
                if to == node && !self.reversed[edge] && count[from] > 0 {
                    self.reversed[edge] = true;
                    count[node] -= 1;
                    count[from] += 1;
                }
            }
            queue.push_back(node);
        }
    }

    /// The layer of each node: 0 with nothing above it, otherwise one more
    /// than the lowest node above it. `order` must be topological, so those
    /// already have their layer when a node is reached.
    fn layers(&self, order: &[usize]) -> Vec<usize> {
        let mut layers = vec![0; order.len()];
        for &node in order {
            for &edge in &self.touching[node] {
                let (upper, lower) = self.downward(edge);
                if lower == node {
                    layers[node] = layers[node].max(layers[upper] + 1);
                }
            }
        }
        layers
    }
}

/// The columns of every layer. A slot is a node, by its index, or a waypoint,
/// numbered after the nodes.
struct Columns {
    /// The slots of each layer. Their order here has no meaning.
    layers: Vec<Vec<usize>>,
    /// The column of each slot.
    position: Vec<usize>,
    /// The slots linked to each slot, in the layer above and in the one below.
    above: Vec<Vec<usize>>,
    below: Vec<Vec<usize>>,
    /// The first waypoint of each edge, from its upper end down, and how many
    /// it has.
    waypoints: Vec<(usize, usize)>,
}

impl Columns {
    /// Gives every node a column in map order, then every waypoint.
    fn new(graph: &Graph, layer: &[usize]) -> Self {
        let between = |edge| {
            let (upper, lower) = graph.downward(edge);
            layer[lower] - layer[upper] - 1
        };
        let edges = 0..graph.ends.len();
        let total: usize = edges.clone().map(between).sum();
        let keep = total <= MAX_WAYPOINTS;
        let slots = layer.len() + if keep { total } else { 0 };
        let mut columns = Columns {
            layers: vec![Vec::new(); layer.iter().max().map_or(0, |last| last + 1)],
            position: Vec::with_capacity(slots),
            above: vec![Vec::new(); slots],
            below: vec![Vec::new(); slots],
            waypoints: Vec::with_capacity(edges.len()),
        };
        for &layer in layer {
            columns.add(layer);
        }
        for edge in edges {
            let (upper, lower) = graph.downward(edge);
            let (first, count) = (columns.position.len(), between(edge));
            if count > 0 && !keep {
                columns.waypoints.push((first, 0));
                continue;
            }
            columns.waypoints.push((first, count));
            let mut last = upper;
            for step in 1..=count {
                let slot = columns.add(layer[upper] + step);
                columns.link(last, slot);
                last = slot;
            }
            columns.link(last, lower);
        }
        columns
    }

    /// Adds a slot at the end of `layer`.
    fn add(&mut self, layer: usize) -> usize {
        let slot = self.position.len();
        self.position.push(self.layers[layer].len());
        self.layers[layer].push(slot);
        slot
    }

    fn link(&mut self, upper: usize, lower: usize) {
        self.below[upper].push(lower);
        self.above[lower].push(upper);
    }

    /// Counts the pairs of links that cross.
    ///
    /// Two links between the same two layers cross when their upper ends are
    /// in one order and their lower ends in the other. Links sharing an end
    /// never cross.
    fn crossings(&self) -> usize {
        let mut total = 0;
        let mut links: Vec<(usize, usize)> = Vec::new();
        // How many links so far end at each column, as a Fenwick tree: both
        // adding one and summing a range take log(columns) steps.
        let mut tree: Vec<usize> = Vec::new();
        for (row, slots) in self.layers.iter().enumerate().skip(1) {
            links.clear();
            for &lower in slots {
                for &upper in &self.above[lower] {
                    links.push((self.position[upper], self.position[lower]));
                }
            }
            links.sort_unstable();
            tree.clear();
            tree.resize(self.layers[row].len() + 1, 0);
            for (before, &(_, bottom)) in links.iter().enumerate() {
                // Of the links that start further left, or at the same
                // column, those that do not end further right.
                let (mut at, mut left) = (bottom + 1, 0);
                while at > 0 {
                    left += tree[at];
                    at &= at - 1;
                }
                total += before - left;
                at = bottom + 1;
                while at < tree.len() {
                    tree[at] += 1;
                    at += at & at.wrapping_neg();
                }
            }
        }
        total
    }

    /// Moves the slots of each layer under (or over) those they link to.
    ///
    /// Going `downward`, layers 1, 2, … are visited in turn and each slot's
    /// neighbours are in the layer above; going up, the layers are visited
    /// from the second last to the first and the neighbours are below. A
    /// slot's barycenter is the mean position of its neighbours, or its own
    /// position without any; the layer is sorted by barycenter, ties by
    /// current position. Each layer uses the positions just given to the
    /// previous one.
    #[expect(
        clippy::cast_precision_loss,
        reason = "positions are far below 2^52, where f64 is exact"
    )]
    fn reorder(&mut self, downward: bool) {
        let count = self.layers.len();
        for step in 1..count {
            let (layer, linked) = if downward {
                (step, &self.above)
            } else {
                (count - 1 - step, &self.below)
            };
            let mut order: Vec<(f64, usize, usize)> = self.layers[layer]
                .iter()
                .map(|&slot| {
                    let position = self.position[slot];
                    let neighbours = &linked[slot];
                    let barycenter = if neighbours.is_empty() {
                        position as f64
                    } else {
                        let sum: usize = neighbours.iter().map(|&n| self.position[n]).sum();
                        sum as f64 / neighbours.len() as f64
                    };
                    (barycenter, position, slot)
                })
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (position, (_, _, slot)) in order.into_iter().enumerate() {
                self.position[slot] = position;
            }
        }
    }
}

/// Places every resource and route of `map` in layers, so that each edge goes
/// down except those that close a cycle.
///
/// The steps are the graph, a topological order that reverses the edges
/// closing a cycle, the layers, and finally the positions. An edge between
/// layers that are not adjacent takes a column in each layer between, its
/// [`Edge::via`], so a frontend can draw it around the nodes there. Within a
/// layer, nodes first take columns 0, 1, 2… in map order, then waypoints;
/// four reordering passes, alternately down and up, then move them to reduce
/// crossings, and the ordering with the fewest crossings is kept. The same map
/// always gives the same layout.
#[must_use]
pub fn layout(map: &DependencyMap) -> Layout {
    let nodes = nodes(map);
    let mut edges = edges(map);
    let mut graph = Graph::new(&nodes, &edges);
    let order = graph.topological_order();
    let layers = graph.layers(&order);
    let mut columns = Columns::new(&graph, &layers);

    // A pass can add crossings, so keep the best ordering, not the last.
    let mut best = columns.position.clone();
    let mut fewest = columns.crossings();
    for downward in [true, false, true, false] {
        columns.reorder(downward);
        let current = columns.crossings();
        if current < fewest {
            best.clone_from(&columns.position);
            fewest = current;
        }
    }

    for (index, edge) in edges.iter_mut().enumerate() {
        edge.reversed = graph.reversed[index];
        let (first, count) = columns.waypoints[index];
        let (upper, _) = graph.downward(index);
        edge.via = (0..count)
            .map(|step| Waypoint {
                layer: layers[upper] + 1 + step,
                position: best[first + step],
            })
            .collect();
        if edge.reversed {
            edge.via.reverse();
        }
    }
    let nodes = nodes
        .into_iter()
        .enumerate()
        .map(|(index, node)| PlacedNode {
            node,
            layer: layers[index],
            position: best[index],
        })
        .collect();
    Layout { nodes, edges }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{edges, layout, nodes, Columns, Edge, Graph, Layout, Node, PlacedNode, Waypoint};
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
        let mut graph = Graph::new(&nodes, &edges);
        let order = graph.topological_order();
        for (edge, reversed) in edges.iter_mut().zip(&graph.reversed) {
            edge.reversed = *reversed;
        }
        (order.iter().map(|&n| nodes[n].clone()).collect(), edges)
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
            via: vec![],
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
                reversed: true,
                via: vec![],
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
    /// order; every layer's positions, waypoints included, 0, 1, 2… without
    /// gaps; every edge going down, a reversed one from `to` up to `from`,
    /// with a waypoint in each layer between; the layer count.
    fn assert_valid_layout(map: &DependencyMap, layout: &Layout) {
        let placed: Vec<Node> = layout.nodes().iter().map(|p| p.node.clone()).collect();
        assert_eq!(placed, nodes(map), "every node once, in map order");

        let mut per_layer: HashMap<usize, Vec<usize>> = HashMap::new();
        for p in layout.nodes() {
            per_layer.entry(p.layer).or_default().push(p.position);
        }
        for w in layout.edges().iter().flat_map(|edge| &edge.via) {
            per_layer.entry(w.layer).or_default().push(w.position);
        }
        for (layer, positions) in &per_layer {
            // Reordering moves nodes, so positions need not follow map order.
            let mut sorted = positions.clone();
            sorted.sort_unstable();
            let expected: Vec<usize> = (0..positions.len()).collect();
            assert_eq!(sorted, expected, "positions of layer {layer}");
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
            let mut passed: Vec<usize> = edge.via.iter().map(|w| w.layer).collect();
            if edge.reversed {
                passed.reverse();
            }
            let between: Vec<usize> = (layer_of[upper] + 1..layer_of[lower]).collect();
            assert_eq!(passed, between, "one waypoint per layer: {edge:?}");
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

    /// A and B lead to Y, C to X, but X is left of Y. The slots are numbered
    /// a, b, c, x, y.
    fn crossed() -> Columns {
        let graph = Graph {
            ends: vec![(0, 4), (1, 4), (2, 3)],
            reversed: vec![false; 3],
            touching: vec![vec![0], vec![1], vec![2], vec![2], vec![0, 1]],
        };
        Columns::new(&graph, &[0, 0, 0, 1, 1])
    }

    #[test]
    fn crossings_count_pairs_in_opposite_order_but_not_shared_ends() {
        let mut columns = crossed();
        // c → x crosses a → y and b → y; a → y and b → y share y.
        assert_eq!(columns.crossings(), 2);

        columns.position.swap(3, 4);
        assert_eq!(columns.crossings(), 0);
    }

    #[test]
    fn reorder_moves_each_node_to_the_mean_position_of_its_neighbours() {
        let mut columns = crossed();
        // Downward: y has a and b above, mean 0.5; x has c, mean 2.0.
        columns.reorder(true);

        assert_eq!(columns.position, [0, 1, 2, 1, 0], "the first layer stays");
        assert_eq!(columns.crossings(), 0);
    }

    #[test]
    fn an_edge_that_skips_layers_gets_a_place_in_each() {
        // a → [ab] → b → [bc] → c, and c also needs a directly.
        let map = map(
            &["a", "b", "c"],
            &[("ab", "b", &["a"]), ("bc", "c", &["b", "a"])],
        );
        let layout = layout(&map);

        assert_valid_layout(&map, &layout);
        let long = layout
            .edges()
            .iter()
            .find(|edge| edge.from == resource("a") && edge.to == route("bc"))
            .expect("the edge is in the map");
        assert_eq!(
            long.via,
            [
                Waypoint {
                    layer: 1,
                    position: 1
                },
                Waypoint {
                    layer: 2,
                    position: 1
                }
            ]
        );
    }

    #[test]
    fn too_many_waypoints_are_left_out() {
        // A chain, and an edge from its start to every step of it.
        let names: Vec<String> = (0..350).map(|i| format!("r{i}")).collect();
        let mut map = DependencyMap::new();
        let id = |i: usize| ResourceId::new(names[i].clone()).expect("valid ID");
        for name in &names {
            let resource = create_resource(name.clone(), "Test".to_string());
            map.insert(resource.expect("valid")).expect("distinct");
        }
        for i in 1..names.len() {
            let mut needs = vec![id(i - 1)];
            if i > 1 {
                needs.push(id(0));
            }
            let route = RouteId::new(format!("p{i}")).expect("valid ID");
            let route = Route::new(route, "Test".to_string(), id(i), needs).expect("valid");
            map.insert_route(route).expect("fits the map");
        }
        let layout = layout(&map);

        assert_eq!(layout.layer_count(), 2 * names.len() - 1);
        assert!(layout.edges().iter().all(|edge| edge.via.is_empty()));
    }

    #[test]
    fn layout_reorders_nodes_to_remove_crossings() {
        // In map order x-route is left of y-route, under a and b instead of c.
        let map = map(
            &["a", "b", "c", "x", "y"],
            &[("x-route", "x", &["c"]), ("y-route", "y", &["a", "b"])],
        );
        let layout = layout(&map);

        assert_valid_layout(&map, &layout);
        assert_eq!(columns(&map).crossings(), 2);
        assert_eq!(crossings_of(&map, &layout), 0);
        assert_eq!(
            layout.nodes(),
            [
                placed(resource("a"), 0, 0),
                placed(resource("b"), 0, 1),
                placed(resource("c"), 0, 2),
                placed(resource("x"), 2, 1),
                placed(resource("y"), 2, 0),
                placed(route("x-route"), 1, 1),
                placed(route("y-route"), 1, 0),
            ]
        );
    }

    /// The columns of `map` with nodes and waypoints in map order, as before
    /// reordering.
    fn columns(map: &DependencyMap) -> Columns {
        let mut graph = Graph::new(&nodes(map), &edges(map));
        let order = graph.topological_order();
        Columns::new(&graph, &graph.layers(&order))
    }

    /// The crossings of the layout as computed.
    fn crossings_of(map: &DependencyMap, layout: &Layout) -> usize {
        let mut columns = columns(map);
        for (slot, placed) in layout.nodes().iter().enumerate() {
            columns.position[slot] = placed.position;
        }
        for (edge, &(first, _)) in layout.edges().iter().zip(&columns.waypoints) {
            let mut via = edge.via.clone();
            via.sort_by_key(|w| w.layer);
            for (step, waypoint) in via.iter().enumerate() {
                columns.position[first + step] = waypoint.position;
            }
        }
        columns.crossings()
    }

    proptest! {
        #[test]
        fn reordering_never_adds_crossings(map in any_map()) {
            let layout = layout(&map);
            prop_assert!(crossings_of(&map, &layout) <= columns(&map).crossings());
        }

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
