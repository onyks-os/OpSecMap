<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# OpSecMap desktop preview

A Tauri 2 and Svelte window over the OpSecMap library, for testers and
**fictional maps only**: the encryption has not been independently reviewed.
The plan and its security rules are in
[ADR 0003](../docs/decisions/0003-a-tauri-preview-first-then-an-egui-desktop-app.md).

| Path | Contents |
| :--- | :--- |
| `src-tauri/src/main.rs` | The commands the web view may call, each a thin wrapper, and the native file dialogs. |
| `src-tauri/src/state.rs` | The map held by the app, a file waiting for its password, every operation on them, and the views returned to the web view. Tested without a window. |
| `src-tauri/Cargo.toml` | The crate `opsecmap-desktop`, with its own `Cargo.lock`, outside the library's. |
| `src-tauri/tauri.conf.json` | Window, Content Security Policy, build commands. |
| `src-tauri/capabilities/` | What the web view may call: only the app's own commands. |
| `src/App.svelte` | The page: file panels, tables, forms, scenario and result. It shows what the commands return and never computes access itself. |
| `src/lib/Graph.svelte`, `src/lib/graph.js` | The graph, drawn from the library's layout: only pixels are computed here. |
| `tests/` | Frontend tests, run with Node's test runner. |
| `scripts/check-licenses.mjs` | Fails if an npm package has a license outside the allowed list. |

## Run it

Linux needs WebKitGTK and a few other libraries. On Fedora:

```sh
sudo dnf install webkit2gtk4.1-devel openssl-devel librsvg2-devel libxdo-devel
```

On Debian or Ubuntu: `libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev`.
Then, with Node.js 22 and Rust 1.94 or later:

```sh
cd desktop
npm ci             # exact versions from package-lock.json
npm run tauri dev  # opens the window, reloading on changes
```

`npm run tauri build -- --bundles deb` builds the release binary and a Debian
package in `src-tauri/target/release/bundle/deb/`; CI uploads the package as
the `opsecmap-preview-linux` artifact. How testers install and use it:
[Try the desktop preview](../docs/web/how-to/try-the-desktop-preview.md).

## Checks

```sh
npm audit
npm run licenses
npm test           # drawing code, and labels shown as text
npm run build      # the crate needs the web assets in dist/ to compile
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo audit --file src-tauri/Cargo.lock
```

CI runs the same checks and the release build in the `desktop` job.

## Security rules

- The capabilities grant the web view only the app's own commands. The dialog
  plugin is registered but used from Rust only, so the web view cannot open a
  dialog or a file by itself, and never receives a path.
- Text from a map is placed with Svelte's `{…}`, which escapes it; `{@html}`
  is never used, and a test fails if it appears.
- Passwords cross the IPC as strings and are moved into `Zeroizing` buffers at
  once; the web view's own copies cannot be cleared, which is why the preview
  is for fictional maps.
