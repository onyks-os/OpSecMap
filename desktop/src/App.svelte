<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->
<script>
  import { invoke } from "@tauri-apps/api/core";

  // Text from Rust is shown with {…}, which escapes it; never with {@html}.
  let reply = $state("");

  async function ping() {
    try {
      reply = await invoke("ping");
    } catch (error) {
      reply = `The app did not answer: ${error}`;
    }
  }
</script>

<header class="banner" role="note">
  <strong>Preview.</strong> For fictional maps only: the encryption has not been
  independently reviewed. Do not enter real accounts, devices or recovery codes.
</header>

<main>
  <h1>OpSecMap</h1>
  <button type="button" onclick={ping}>Ask the library its version</button>
  <p role="status">{reply}</p>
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
    padding: 1.5rem 1rem;
  }
  button {
    font: inherit;
    padding: 0.4rem 0.9rem;
  }
  button:focus-visible {
    outline: 3px solid #1a5fb4;
    outline-offset: 2px;
  }
</style>
