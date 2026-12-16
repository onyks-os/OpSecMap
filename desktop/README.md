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
| `src-tauri/src/main.rs` | The commands the web view may call, each a thin wrapper. |
| `src-tauri/src/state.rs` | The map held by the app, every operation on it, and the views returned to the web view. Tested without a window. |
| `src-tauri/Cargo.toml` | The crate `opsecmap-desktop`, with its own `Cargo.lock`, outside the library's. |
| `src-tauri/tauri.conf.json` | Window, Content Security Policy, build commands. |
| `src-tauri/capabilities/` | What the web view may call: only the app's own commands. |
| `src/` | The Svelte interface. It shows what the commands return and never computes access itself. |
| `scripts/check-licenses.mjs` | Fails if an npm package has a license outside the allowed list. |

## Run it

Linux needs WebKitGTK and a few other libraries. On Fedora:

```sh
sudo dnf install webkit2gtk4.1-devel openssl-devel librsvg2-devel libxdo-devel
```

On Debian or Ubuntu: `libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev`.
Then, with Node.js 22 and Rust 1.92 or later:

```sh
cd desktop
npm ci             # exact versions from package-lock.json
npm run tauri dev  # opens the window, reloading on changes
```

`npm run tauri build -- --no-bundle` builds the release binary in
`src-tauri/target/release/`. Installers are not built yet.

## Checks

```sh
npm audit
npm run licenses
npm run build      # the crate needs the web assets in dist/ to compile
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo audit --file src-tauri/Cargo.lock
```

CI runs the same checks and the release build in the `desktop` job.
