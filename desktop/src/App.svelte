<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->
<script>
  import { invoke } from "@tauri-apps/api/core";

  // Every value below comes from Rust. Text is shown with {…}, which escapes
  // it; never with {@html}, because a map's labels are untrusted input.
  let map = $state({ resources: [], routes: [], layout: { layerCount: 0, nodes: [], edges: [] } });
  let error = $state("");
  let result = $state(null);

  let newResource = $state({ id: "", label: "" });
  let newRoute = $state({ id: "", label: "", target: "", prerequisites: [] });
  // Resource ID → "initial", "excluded" or "" for the scenario.
  let scenario = $state({});

  const STATUS_TEXT = {
    excluded: ["✕", "excluded by the scenario"],
    availableAtStart: ["●", "available at start"],
    accessibleVia: ["✓", "accessible via"],
    notAccessible: ["⊘", "not accessible with the documented procedures"],
    undetermined: ["?", "undetermined: documentation incomplete or not declared"],
  };

  /** Calls a command; on success replaces the map, on failure shows the error. */
  async function edit(command, args = {}) {
    try {
      map = await invoke(command, args);
      error = "";
      result = null;
      return true;
    } catch (e) {
      error = e?.message ?? String(e);
      return false;
    }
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
    try {
      result = await invoke("evaluate", { initial: pick("initial"), excluded: pick("excluded") });
      error = "";
    } catch (e) {
      error = e?.message ?? String(e);
      result = null;
    }
  }

  edit("get_map");
</script>

<header class="banner" role="note">
  <strong>Preview.</strong> For fictional maps only: the encryption has not been
  independently reviewed. Do not enter real accounts, devices or recovery codes.
</header>

<main>
  <h1>OpSecMap</h1>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <section aria-labelledby="resources-title">
    <h2 id="resources-title">Resources</h2>
    {#if map.resources.length === 0}
      <p>No resources yet.</p>
    {:else}
      <table>
        <thead><tr><th>ID</th><th>Label</th><th>Documentation</th><th></th></tr></thead>
        <tbody>
          {#each map.resources as resource (resource.id)}
            <tr>
              <td><code>{resource.id}</code></td>
              <td>{resource.label}</td>
              <td>
                <select
                  aria-label={`Documentation of ${resource.id}`}
                  value={resource.coverage}
                  onchange={(e) => edit("set_coverage", { id: resource.id, coverage: e.currentTarget.value })}
                >
                  <option value="unknown">unknown</option>
                  <option value="incomplete">incomplete</option>
                  <option value="complete">complete</option>
                </select>
              </td>
              <td>
                <button type="button" onclick={() => edit("remove_resource", { id: resource.id })}>
                  Remove <span class="visually-hidden">{resource.id}</span>
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    <form onsubmit={addResource}>
      <label>ID <input bind:value={newResource.id} required /></label>
      <label>Label <input bind:value={newResource.label} required /></label>
      <button type="submit">Add resource</button>
    </form>
  </section>

  <section aria-labelledby="routes-title">
    <h2 id="routes-title">Routes</h2>
    <p class="hint">A route needs <em>all</em> its prerequisites; any one route to a target is enough.</p>
    {#if map.routes.length === 0}
      <p>No routes yet.</p>
    {:else}
      <table>
        <thead><tr><th>ID</th><th>Label</th><th>Target</th><th>Needs all of</th><th></th></tr></thead>
        <tbody>
          {#each map.routes as route (route.id)}
            <tr>
              <td><code>{route.id}</code></td>
              <td>{route.label}</td>
              <td><code>{route.target}</code></td>
              <td>{route.prerequisites.join(" + ")}</td>
              <td>
                <button type="button" onclick={() => edit("remove_route", { id: route.id })}>
                  Remove <span class="visually-hidden">{route.id}</span>
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if map.resources.length > 0}
      <form onsubmit={addRoute}>
        <label>ID <input bind:value={newRoute.id} required /></label>
        <label>Label <input bind:value={newRoute.label} required /></label>
        <label>
          Target
          <select bind:value={newRoute.target} required>
            <option value="" disabled>choose…</option>
            {#each map.resources as resource (resource.id)}
              <option value={resource.id}>{resource.id}</option>
            {/each}
          </select>
        </label>
        <fieldset>
          <legend>Prerequisites, all needed</legend>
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
      <table>
        <thead><tr><th>Resource</th><th>In the scenario</th></tr></thead>
        <tbody>
          {#each map.resources as resource (resource.id)}
            <tr>
              <td><code>{resource.id}</code></td>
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
            <li class={item.status}>
              <span aria-hidden="true">{STATUS_TEXT[item.status][0]}</span>
              <code>{item.id}</code>: {STATUS_TEXT[item.status][1]}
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
                <code>{blocked.route}</code> → <code>{blocked.target}</code>: missing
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
    max-width: 60rem;
  }
  section {
    margin-block: 1.5rem;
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
  form {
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
  .statuses {
    list-style: none;
    padding: 0;
  }
  .statuses li {
    padding: 0.2rem 0;
  }
  .statuses span {
    display: inline-block;
    width: 1.5rem;
    font-weight: bold;
  }
  .excluded span,
  .notAccessible span {
    color: #b00020;
  }
  .availableAtStart span,
  .accessibleVia span {
    color: #1a7f37;
  }
  .undetermined span {
    color: #8a6100;
  }
  button,
  input,
  select {
    font: inherit;
  }
  :focus-visible {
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
