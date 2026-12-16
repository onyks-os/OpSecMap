// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Tests for the drawing code, with Node's own test runner: `npm test`.

import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compile } from "svelte/compiler";
import { render } from "svelte/server";

import { GAP, placeGraph, RESOURCE, shorten, STATUS } from "../src/lib/graph.js";

const SOURCE = new URL("../src/", import.meta.url);

/** A map as the Rust command returns it: email reached from phone by route r. */
const MAP = {
  resources: [
    { id: "email", label: "Test email", coverage: "unknown" },
    { id: "phone", label: "Test phone", coverage: "unknown" },
  ],
  routes: [{ id: "r", label: "Test route", target: "email", prerequisites: ["phone"] }],
  layout: {
    layerCount: 3,
    nodes: [
      { kind: "resource", id: "email", layer: 2, position: 0 },
      { kind: "resource", id: "phone", layer: 0, position: 0 },
      { kind: "route", id: "r", layer: 1, position: 0 },
    ],
    edges: [
      { from: { kind: "resource", id: "phone" }, to: { kind: "route", id: "r" }, reversed: false },
      { from: { kind: "route", id: "r" }, to: { kind: "resource", id: "email" }, reversed: false },
    ],
  },
};

test("layers go down and columns go right", () => {
  const picture = placeGraph(MAP.layout);
  const at = (id) => picture.nodes.find((node) => node.id === id);
  assert.ok(at("phone").y < at("r").y && at("r").y < at("email").y);
  assert.equal(at("phone").x, at("email").x);
  assert.equal(picture.edges.length, 2);
});

test("a narrow layer is centered on the widest one", () => {
  const picture = placeGraph({
    layerCount: 2,
    nodes: [
      { kind: "resource", id: "a", layer: 0, position: 0 },
      { kind: "resource", id: "b", layer: 0, position: 1 },
      { kind: "resource", id: "c", layer: 1, position: 0 },
    ],
    edges: [],
  });
  const [a, b, c] = picture.nodes;
  assert.equal(b.x - a.x, RESOURCE.width + GAP.x);
  assert.equal(c.x, (a.x + b.x) / 2);
  assert.ok(picture.width >= b.x + RESOURCE.width / 2);
});

test("a reversed edge leaves from the top and points back up", () => {
  const picture = placeGraph({
    layerCount: 2,
    nodes: [
      { kind: "resource", id: "a", layer: 0, position: 0 },
      { kind: "resource", id: "b", layer: 1, position: 0 },
    ],
    edges: [{ from: { kind: "resource", id: "b" }, to: { kind: "resource", id: "a" }, reversed: true }],
  });
  const [a, b] = picture.nodes;
  const [x1, y1] = picture.edges[0].path.split(" ").slice(1, 3).map(Number);
  assert.deepEqual([x1, y1], [b.x, b.y - RESOURCE.height / 2]);
  assert.ok(picture.edges[0].path.endsWith(`${a.x} ${a.y + RESOURCE.height / 2}`));
});

test("an empty map gives a small empty picture", () => {
  const picture = placeGraph({ layerCount: 0, nodes: [], edges: [] });
  assert.deepEqual([picture.nodes, picture.edges], [[], []]);
  assert.ok(picture.width > 0 && picture.height > 0);
});

test("shorten cuts long text by characters, not bytes", () => {
  assert.equal(shorten("short", 10), "short");
  assert.equal(shorten("abcdefghij", 5), "abcd…");
  assert.equal(shorten("ééééé", 3), "éé…");
});

test("every status has an icon and a text", () => {
  for (const name of ["excluded", "availableAtStart", "accessibleVia", "notAccessible", "undetermined"]) {
    assert.ok(STATUS[name].icon && STATUS[name].text, name);
  }
});

test("a label that looks like HTML is drawn as text", async () => {
  // Compiles the component for the server, next to node_modules so that
  // its `svelte` imports resolve, and renders it with a hostile label.
  const folder = new URL("../node_modules/.opsecmap-test/", import.meta.url);
  await mkdir(folder, { recursive: true });
  try {
    const source = await readFile(new URL("lib/Graph.svelte", SOURCE), "utf8");
    const { js } = compile(source, { generate: "server", filename: "Graph.svelte" });
    const helper = pathToFileURL(fileURLToPath(new URL("lib/graph.js", SOURCE))).href;
    await writeFile(new URL("Graph.js", folder), js.code.replace('"./graph.js"', JSON.stringify(helper)));
    const { default: Graph } = await import(new URL("Graph.js", folder).href);

    const hostile = "<img src=x onerror=alert(1)>";
    const map = structuredClone(MAP);
    map.resources[1].label = hostile;
    const { body } = render(Graph, { props: { map } });

    assert.ok(!body.includes("<img"), body);
    assert.ok(body.includes("&lt;img src=x onerror=alert(1)>"), body);
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
});

// Component comments say "raw HTML" so that this plain search has no exceptions.
test("no component inserts raw HTML", async () => {
  const files = await readdir(SOURCE, { recursive: true });
  for (const file of files.filter((name) => name.endsWith(".svelte"))) {
    const source = await readFile(new URL(file, SOURCE), "utf8");
    assert.ok(!source.includes("{@html"), file);
  }
});
