<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later

The map as a graph, drawn from the library's layout. It is a picture only:
every fact in it is also in the tables, which work from the keyboard.
Text is placed with {…}, which escapes it; never with {@html}.
-->
<script>
  import { placeGraph, shorten, size, STATUS } from "./graph.js";

  /** @type {{ map: any, result?: any }} */
  let { map, result = null } = $props();

  let picture = $derived(placeGraph(map.layout));
  let resources = $derived(new Map(map.resources.map((r) => [r.id, r])));
  let routes = $derived(new Map(map.routes.map((r) => [r.id, r])));
  let statuses = $derived(new Map((result?.statuses ?? []).map((s) => [s.id, s])));
  let blocked = $derived(new Set((result?.blocked ?? []).map((b) => b.route)));

  function label(node) {
    return node.kind === "route" ? routes.get(node.id)?.label : resources.get(node.id)?.label;
  }

  function tooltip(node) {
    if (node.kind === "route") {
      const route = routes.get(node.id);
      return `Route ${route.id}: ${route.label}. Needs all of ${route.prerequisites.join(" + ")} to reach ${route.target}.`;
    }
    const resource = resources.get(node.id);
    const status = statuses.get(node.id);
    const text = status ? ` ${STATUS[status.status].text}${status.route ? ` ${status.route}` : ""}.` : "";
    return `Resource ${resource.id}: ${resource.label}.${text}`;
  }
</script>

<figure>
  <div class="scroll">
    <svg
      width={picture.width}
      height={picture.height}
      viewBox={`0 0 ${picture.width} ${picture.height}`}
      role="img"
      aria-label="Graph of the map. The tables below hold the same information."
    >
      <defs>
        <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path d="M 0 0 L 10 5 L 0 10 z" class="arrowhead" />
        </marker>
      </defs>

      {#each picture.edges as edge (edge.key)}
        <path class="edge" class:reversed={edge.reversed} d={edge.path} marker-end="url(#arrow)" />
      {/each}

      {#each picture.nodes as node (node.key)}
        {@const box = size(node.kind)}
        {@const status = statuses.get(node.id)}
        <g
          class="node {node.kind}"
          class:blocked={node.kind === "route" && blocked.has(node.id)}
          data-status={node.kind === "resource" ? status?.status : undefined}
        >
          <title>{tooltip(node)}</title>
          <rect
            x={node.x - box.width / 2}
            y={node.y - box.height / 2}
            width={box.width}
            height={box.height}
            rx={node.kind === "route" ? box.height / 2 : 6}
          />
          {#if node.kind === "resource"}
            <text x={node.x} y={node.y - 4} class="id">
              {#if status}{STATUS[status.status].icon} {/if}{shorten(node.id, 20)}
            </text>
            <text x={node.x} y={node.y + 12} class="label">{shorten(label(node) ?? "", 24)}</text>
          {:else}
            <text x={node.x} y={node.y + 4} class="id">{shorten(node.id, 17)}</text>
          {/if}
        </g>
      {/each}
    </svg>
  </div>
  <figcaption>
    Rectangle: a resource. Pill: a route, which needs <strong>all</strong> the resources
    pointing into it. Several routes into one resource are <strong>alternatives</strong>:
    any one is enough. A dashed arrow closes a cycle and points back up. After an
    evaluation, each resource shows its status icon; hover for the full text.
  </figcaption>
</figure>

<style>
  figure {
    margin: 0.5rem 0;
  }
  .scroll {
    overflow: auto;
    max-height: 32rem;
    border: 1px solid #c8c8cc;
    background: #fff;
  }
  figcaption {
    margin-top: 0.4rem;
    color: #4a4a4f;
    font-size: 0.9rem;
  }
  .edge {
    fill: none;
    stroke: #6b6b70;
    stroke-width: 1.5;
  }
  .edge.reversed {
    stroke-dasharray: 5 4;
  }
  .arrowhead {
    fill: #6b6b70;
  }
  .node rect {
    stroke-width: 1.5;
  }
  .resource rect {
    fill: #eef3fb;
    stroke: #1a5fb4;
  }
  .route rect {
    fill: #f4f4f5;
    stroke: #6b6b70;
  }
  .route.blocked rect {
    stroke: #b00020;
    stroke-dasharray: 4 3;
  }
  text {
    text-anchor: middle;
    font-size: 12px;
    fill: #1d1d1f;
  }
  .id {
    font-family: ui-monospace, monospace;
    font-weight: 600;
  }
  [data-status="excluded"] rect,
  [data-status="notAccessible"] rect {
    fill: #fdecee;
    stroke: #b00020;
  }
  [data-status="availableAtStart"] rect,
  [data-status="accessibleVia"] rect {
    fill: #e7f5ea;
    stroke: #1a7f37;
  }
  [data-status="undetermined"] rect {
    fill: #fff4d6;
    stroke: #8a6100;
  }
</style>
