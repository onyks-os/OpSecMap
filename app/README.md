<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# OpSecMap egui app

The desktop app for real maps, written in Rust with
[egui](https://github.com/emilk/egui), as decided in
[ADR 0003](../docs/decisions/0003-a-tauri-preview-first-then-an-egui-desktop-app.md).
There is no web view: passwords and decrypted maps stay in buffers the app can
clear. It is **in development**; until the encryption is independently
reviewed, use fictional maps.

| Path | Contents |
| :--- | :--- |
| `src/main.rs` | Starts the window. |
| `src/editor.rs` | The map, the scenario's roles, the layout and the evaluation; every change goes through the library. Tested without a window. |
| `src/panels.rs` | The warning, tables, forms, scenario and result as text: everything the graph shows, usable from the keyboard. |
| `Cargo.toml` | The crate `opsecmap-app`, with its own `Cargo.lock`, outside the library's. |

## Run it

With Rust 1.95 or later, from the repository root:

```sh
cargo run --manifest-path app/Cargo.toml
```

Linux needs OpenGL and xkbcommon, which desktop systems already have; to build
on a minimal Debian or Ubuntu: `libxkbcommon-dev libwayland-dev libgl-dev`.

## Checks

```sh
cd app
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo audit
```

CI runs the same checks and a release build in the `app` job.
