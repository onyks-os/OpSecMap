<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later

The preview's only page. Every value comes from the Rust commands; this file
only shows them and sends back what the user does (ADR 0003). Text is shown
with {…}, which escapes it, never with {@html}: a map's labels are untrusted.
-->
<script>
  import { invoke } from "@tauri-apps/api/core";
  import Graph from "./lib/Graph.svelte";
  import { STATUS } from "./lib/graph.js";

  const EMPTY = { resources: [], routes: [], layout: { layerCount: 0, nodes: [], edges: [] } };

  let map = $state(EMPTY);
  let result = $state(null);
  let error = $state("");
  let notice = $state("");
  /** The map changed since it was opened or saved. */
  let changed = $state(false);
  /** The file step in progress: null, "confirm", "password", "save" or "export". */
  let step = $state(null);
  let pickedName = $state("");

  let newResource = $state({ id: "", label: "" });
  let newRoute = $state({ id: "", label: "", target: "", prerequisites: [] });
  /** Resource ID → "initial", "excluded" or "" for the scenario. */
  let scenario = $state({});
  // Password fields are emptied as soon as they are sent.
  let password = $state("");
  let repeat = $state("");

  /** Runs a command; on success clears the error and returns its answer. */
  async function call(command, args = {}) {
    try {
      const answer = await invoke(command, args);
      error = "";
      return { ok: true, answer };
    } catch (e) {
      error = e?.message ?? String(e);
      notice = "";
      return { ok: false };
    }
  }

  /** Runs an editing command, which answers with the whole map. */
  async function edit(command, args) {
    const { ok, answer } = await call(command, args);
    if (ok) {
      map = answer;
      result = null;
      notice = "";
      changed = true;
    }
    return ok;
  }

  async function addResource(event) {
    event.preventDefault();
    if (await edit("add_resource", { ...newResource })) {
      newResource = { id: "", label: "" };
    }
  }

  async function addRoute(event) {
    event.preventDefault();
    if (await edit("add_route", { ...newRoute, prerequisites: [...newRoute.prerequisites] })) {
      newRoute = { id: "", label: "", target: "", prerequisites: [] };
    }
  }

  async function evaluate() {
    const pick = (role) => map.resources.map((r) => r.id).filter((id) => scenario[id] === role);
    const { ok, answer } = await call("evaluate", { initial: pick("initial"), excluded: pick("excluded") });
    result = ok ? answer : null;
  }

  /** A sentence from a Rust message, which starts in lower case. */
  function sentence(message) {
    return `${message[0].toUpperCase()}${message.slice(1)}.`;
  }

  function opened(answer) {
    map = answer;
    result = null;
    scenario = {};
    changed = false;
    step = null;
    notice = `Opened ${pickedName}: ${answer.resources.length} resources and ${answer.routes.length} routes.`;
  }

  async function chooseFile() {
    step = null;
    const { ok, answer } = await call("pick_file_to_open");
    if (!ok || answer === null) return;
    pickedName = answer.name;
    if (answer.encrypted) {
      step = "password";
      return;
    }
    const open = await call("open_picked", { password: null });
    if (open.ok) opened(open.answer);
  }

  function startOpen() {
    if (changed && map.resources.length > 0) {
      step = "confirm";
    } else {
      chooseFile();
    }
  }

  async function openWithPassword(event) {
    event.preventDefault();
    const sent = password;
    password = "";
    const { ok, answer } = await call("open_picked", { password: sent });
    if (ok) opened(answer);
  }

  async function save(event) {
    event.preventDefault();
    const sent = { password, repeat };
    password = "";
    repeat = "";
    const { ok, answer } = await call("save_as", sent);
    if (ok && answer !== null) {
      notice = sentence(answer);
      changed = false;
      step = null;
    }
  }

  async function exportPlain() {
    const { ok, answer } = await call("export_as");
    if (ok && answer !== null) {
      notice = sentence(answer);
      step = null;
    }
  }

  function cancel() {
    password = "";
    repeat = "";
    step = null;
  }

  call("get_map").then(({ ok, answer }) => {
    if (ok) map = answer;
  });
</script>

<header class="banner" role="note">
  <strong>Preview.</strong> For fictional maps only: the encryption has not been
  independently reviewed, and the web view keeps copies of what you type in memory.
  Do not enter real accounts, devices or recovery codes.
</header>

<main>
  <div class="title">
    <h1>OpSecMap</h1>
    <nav aria-label="File">
      <button type="button" onclick={startOpen}>Open…</button>
      <button type="button" onclick={() => (step = "save")} disabled={map.resources.length === 0}>
        Save encrypted…
      </button>
      <button type="button" onclick={() => (step = "export")} disabled={map.resources.length === 0}>
        Export plain text…
      </button>
    </nav>
  </div>

  {#if step === "confirm"}
    <section class="panel" aria-labelledby="confirm-title">
      <h2 id="confirm-title">Open another map?</h2>
      <p>The current map has changes that are not saved. Opening a file replaces it.</p>
      <button type="button" onclick={chooseFile}>Choose a file anyway</button>
      <button type="button" onclick={cancel}>Cancel</button>
    </section>
  {:else if step === "password"}
    <form class="panel" onsubmit={openWithPassword} aria-labelledby="open-title">
      <h2 id="open-title">Open {pickedName}</h2>
      <label>
        Password
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" autocomplete="off" bind:value={password} required autofocus />
      </label>
      <button type="submit">Open</button>
      <button type="button" onclick={cancel}>Cancel</button>
    </form>
  {:else if step === "save"}
    <form class="panel" onsubmit={save} aria-labelledby="save-title">
      <h2 id="save-title">Save encrypted</h2>
      <p>Choose a password, then where to save. If you forget it, the map cannot be recovered.</p>
      <label>
        New password
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" autocomplete="new-password" bind:value={password} required autofocus />
      </label>
      <label>
        Repeat password
        <input type="password" autocomplete="new-password" bind:value={repeat} required />
      </label>
      <button type="submit">Choose where to save…</button>
      <button type="button" onclick={cancel}>Cancel</button>
    </form>
  {:else if step === "export"}
    <section class="panel warning" aria-labelledby="export-title">
      <h2 id="export-title">Export as plain text</h2>
      <p>
        The file will <strong>not be encrypted</strong>: anyone who can read it sees the whole
        map. Use it for fictional maps, reading, or version control.
      </p>
      <button type="button" onclick={exportPlain}>Choose where to export…</button>
      <button type="button" onclick={cancel}>Cancel</button>
    </section>
  {/if}

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  <p class="notice" role="status">{notice}</p>

  {#if map.resources.length > 0}
    <section aria-labelledby="graph-title">
      <h2 id="graph-title">Graph</h2>
      <Graph {map} {result} />
    </section>
  {/if}

  <section aria-labelledby="resources-title">
    <h2 id="resources-title">Resources</h2>
    {#if map.resources.length === 0}
      <p>No resources yet. Add one below, or open a map.</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th scope="col">ID</th><th scope="col">Label</th><th scope="col">Documentation</th>
            <th scope="col"><span class="visually-hidden">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {#each map.resources as resource (resource.id)}
            <tr>
              <th scope="row"><code>{resource.id}</code></th>
              <td>{resource.label}</td>
              <td>
                <select
                  aria-label={`Documentation of ${resource.id}`}
                  value={resource.coverage}
                  onchange={(e) => edit("set_coverage", { id: resource.id, coverage: e.currentTarget.value })}
                >
                  <option value="unknown">unknown</option>
                  <option value="incomplete">incomplete</option>
                  <option value="complete">complete: every route is documented</option>
                </select>
              </td>
              <td>
                <button type="button" onclick={() => edit("remove_resource", { id: resource.id })}>
                  Remove <span class="visually-hidden">resource {resource.id}</span>
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    <form onsubmit={addResource} class="add">
      <label>ID <input bind:value={newResource.id} required /></label>
      <label>Label <input bind:value={newResource.label} required /></label>
      <button type="submit">Add resource</button>
    </form>
  </section>

  <section aria-labelledby="routes-title">
    <h2 id="routes-title">Routes</h2>
    <p class="hint">A route needs <strong>all</strong> its prerequisites; any one route to a resource is enough.</p>
    {#if map.routes.length === 0}
      <p>No routes yet.</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th scope="col">ID</th><th scope="col">Label</th><th scope="col">Reaches</th>
            <th scope="col">Needs all of</th><th scope="col"><span class="visually-hidden">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {#each map.routes as route (route.id)}
            <tr>
              <th scope="row"><code>{route.id}</code></th>
              <td>{route.label}</td>
              <td><code>{route.target}</code></td>
              <td>{route.prerequisites.join(" + ")}</td>
              <td>
                <button type="button" onclick={() => edit("remove_route", { id: route.id })}>
                  Remove <span class="visually-hidden">route {route.id}</span>
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if map.resources.length > 0}
      <form onsubmit={addRoute} class="add">
        <label>ID <input bind:value={newRoute.id} required /></label>
        <label>Label <input bind:value={newRoute.label} required /></label>
        <label>
          Reaches
          <select bind:value={newRoute.target} required>
            <option value="" disabled>choose…</option>
            {#each map.resources as resource (resource.id)}
              <option value={resource.id}>{resource.id}</option>
            {/each}
          </select>
        </label>
        <fieldset>
          <legend>Needs all of</legend>
          {#each map.resources as resource (resource.id)}
            <label class="inline">
              <input type="checkbox" value={resource.id} bind:group={newRoute.prerequisites} />
              {resource.id}
            </label>
          {/each}
        </fieldset>
        <button type="submit">Add route</button>
      </form>
    {/if}
  </section>

  {#if map.resources.length > 0}
    <section aria-labelledby="scenario-title">
      <h2 id="scenario-title">Scenario</h2>
      <p class="hint">What you have at the start, and what you have lost. The rest follows from the routes.</p>
      <table>
        <thead><tr><th scope="col">Resource</th><th scope="col">In the scenario</th></tr></thead>
        <tbody>
          {#each map.resources as resource (resource.id)}
            <tr>
              <th scope="row"><code>{resource.id}</code></th>
              <td>
                <select aria-label={`${resource.id} in the scenario`} bind:value={scenario[resource.id]}>
                  <option value="">not assumed</option>
                  <option value="initial">available at start</option>
                  <option value="excluded">lost</option>
                </select>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <button type="button" onclick={evaluate}>Evaluate</button>

      {#if result}
        <h3>Result</h3>
        <ul class="statuses">
          {#each result.statuses as item (item.id)}
            <li data-status={item.status}>
              <span class="icon" aria-hidden="true">{STATUS[item.status].icon}</span>
              <code>{item.id}</code>: {STATUS[item.status].text}
              {#if item.route}<code>{item.route}</code>{/if}
            </li>
          {/each}
        </ul>
        <h3>Blocked routes</h3>
        {#if result.blocked.length === 0}
          <p>None.</p>
        {:else}
          <ul>
            {#each result.blocked as blocked (blocked.route)}
              <li>
                <code>{blocked.route}</code> to <code>{blocked.target}</code>: missing
                {blocked.missing.join(", ")}
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    color: #1d1d1f;
    background: #fafafa;
  }
  .banner {
    padding: 0.75rem 1rem;
    background: #fff4d6;
    border-bottom: 2px solid #8a6100;
  }
  main {
    padding: 1rem;
    max-width: 64rem;
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  nav {
    display: flex;
    gap: 0.5rem;
  }
  section {
    margin-block: 1.5rem;
  }
  .panel {
    padding: 0.75rem 1rem;
    margin-block: 1rem;
    border: 1px solid #c8c8cc;
    background: #fff;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
  }
  .panel h2,
  .panel p {
    flex-basis: 100%;
    margin: 0;
  }
  .panel.warning {
    border-left: 4px solid #8a6100;
  }
  table {
    border-collapse: collapse;
    margin-block: 0.5rem;
  }
  th,
  td {
    text-align: left;
    padding: 0.25rem 0.75rem 0.25rem 0;
  }
  tbody th {
    font-weight: normal;
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
  }
  fieldset {
    border: 1px solid #b0b0b0;
  }
  .inline {
    margin-right: 0.75rem;
  }
  .hint {
    color: #4a4a4f;
  }
  .error {
    padding: 0.5rem 0.75rem;
    border-left: 4px solid #b00020;
    background: #fdecee;
  }
  .notice:empty {
    display: none;
  }
  .statuses {
    list-style: none;
    padding: 0;
  }
  .statuses li {
    padding: 0.2rem 0;
  }
  .icon {
    display: inline-block;
    width: 1.5rem;
    font-weight: bold;
  }
  [data-status="excluded"] .icon,
  [data-status="notAccessible"] .icon {
    color: #b00020;
  }
  [data-status="availableAtStart"] .icon,
  [data-status="accessibleVia"] .icon {
    color: #1a7f37;
  }
  [data-status="undetermined"] .icon {
    color: #8a6100;
  }
  button,
  input,
  select {
    font: inherit;
  }
  :global(:focus-visible) {
    outline: 3px solid #1a5fb4;
    outline-offset: 2px;
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
