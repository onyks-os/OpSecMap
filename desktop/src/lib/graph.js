// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Turns the library's layout (layers and positions, no pixels) into drawing
// coordinates. No graph logic lives here: which node goes in which layer and
// column, and which edges close a cycle, all come from Rust.

export const RESOURCE = { width: 168, height: 44 };
export const ROUTE = { width: 136, height: 30 };
export const GAP = { x: 32, y: 60 };
export const PADDING = 20;

/** Pixels between the centers of two neighboring columns. */
const COLUMN = RESOURCE.width + GAP.x;
/** Pixels between the centers of two neighboring layers. */
const ROW = RESOURCE.height + GAP.y;

/** A key that tells resources and routes apart: their IDs are separate. */
export function nodeKey(node) {
  return `${node.kind}:${node.id}`;
}

/** The box of a node of `kind`, as `{ width, height }`. */
export function size(kind) {
  return kind === "route" ? ROUTE : RESOURCE;
}

/**
 * Computes where every node and edge is drawn.
 *
 * Each layer is centered on the widest one. Returns the picture's size, the
 * nodes with their center `x`, `y`, and the edges as SVG path data from the
 * bottom of `from` to the top of `to`; a reversed edge goes from the top of
 * `from` back up to the bottom of `to`.
 */
export function placeGraph(layout) {
  const columns = new Map();
  for (const node of layout.nodes) {
    columns.set(node.layer, (columns.get(node.layer) ?? 0) + 1);
  }
  const widest = Math.max(1, ...columns.values());

  const nodes = layout.nodes.map((node) => {
    const shift = ((widest - columns.get(node.layer)) * COLUMN) / 2;
    return {
      ...node,
      key: nodeKey(node),
      x: PADDING + RESOURCE.width / 2 + shift + node.position * COLUMN,
      y: PADDING + RESOURCE.height / 2 + node.layer * ROW,
    };
  });
  const byKey = new Map(nodes.map((node) => [node.key, node]));

  const edges = layout.edges.map((edge) => {
    const from = byKey.get(nodeKey(edge.from));
    const to = byKey.get(nodeKey(edge.to));
    const side = edge.reversed ? -1 : 1;
    const x1 = from.x;
    const y1 = from.y + (side * size(from.kind).height) / 2;
    const x2 = to.x;
    const y2 = to.y - (side * size(to.kind).height) / 2;
    const bend = (y2 - y1) / 2;
    return {
      ...edge,
      key: `${nodeKey(edge.from)}->${nodeKey(edge.to)}`,
      path: `M ${x1} ${y1} C ${x1} ${y1 + bend}, ${x2} ${y2 - bend}, ${x2} ${y2}`,
    };
  });

  return {
    width: 2 * PADDING + widest * COLUMN - GAP.x,
    height: 2 * PADDING + Math.max(1, layout.layerCount) * ROW - GAP.y,
    nodes,
    edges,
  };
}

/** Shortens `text` to at most `max` characters, ending with "…" if cut. */
export function shorten(text, max) {
  const characters = Array.from(text);
  return characters.length <= max ? text : `${characters.slice(0, max - 1).join("")}…`;
}

/** For each status the library gives: an icon and a text, never color alone. */
export const STATUS = {
  excluded: { icon: "✕", text: "excluded by the scenario" },
  availableAtStart: { icon: "●", text: "available at start" },
  accessibleVia: { icon: "✓", text: "accessible via" },
  notAccessible: { icon: "⊘", text: "not accessible with the documented procedures" },
  undetermined: { icon: "?", text: "undetermined: documentation incomplete or not declared" },
};
