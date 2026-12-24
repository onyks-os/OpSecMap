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
| `src/main.rs` | Starts the window, turns off core dumps, and installs an allocator that clears memory when it is freed. |
| `src/editor.rs` | The map, the scenario's roles, the layout and the evaluation; every change goes through the library. Tested without a window. |
| `src/panels.rs` | The warning, tables, forms, scenario and result as text: everything the graph shows, usable from the keyboard. |
| `src/graph.rs` | The graph: the library's layout turned into cards and curves on the canvas, and editing on it: click, double-click, drag to connect, right-click menus, F2. |
| `src/templates.rs` | Starter templates: common accounts and devices with their usual routes, and what those routes need. |
| `egui-rflow/` | The crate `egui-rflow`, the canvas: pan, zoom, Fit, gliding view changes, a dotted background, and nodes that glide to new places and fade in. Depends only on egui, not on OpSecMap; see its [README](egui-rflow/README.md). |
| `src/theme.rs` | The dark and light palettes, spacing and text sizes, and the status colors for each palette. |
| `src/files.rs` | The File menu: new, open, save encrypted, export as plain JSON, with the CLI's checks. |
| `src/secret.rs` | `SecretText`, the password field's buffer: fixed size, never moved, cleared on drop. |
| `Cargo.toml` | The crate `opsecmap-app`, and a workspace with `egui-rflow` and its own `Cargo.lock`, outside the library's. `cargo test` here checks both crates. |

## Memory

The app keeps passwords and decrypted maps out of memory once it is done with
them, as far as a program can on its own:

- passwords are typed into `SecretText`, whose buffer never grows or moves, so
  no old copy is left behind, and is cleared when the dialog closes;
- egui's own state for the password fields, including its undo history, is
  dropped when the dialog closes;
- every block of memory is cleared when it is freed (`zeroizing-alloc`), which
  covers the short-lived copies made by egui, `serde_json` and the file
  dialogs;
- on Linux, core dumps are off from the start (`PR_SET_DUMPABLE`), which also
  stops other programs of the same user from reading the app's memory without
  root.

It does not clear data still in use, the stack or CPU registers, and it does
not keep memory out of swap: see the guide on hardening the computer.

## Install it

Testers can install the Flatpak that CI builds: see the guide
[Try the desktop app](../docs/web/how-to/try-the-desktop-app.md). It is built
from [`packaging/flatpak-app/`](../packaging/flatpak-app/) with
`make package-flatpak-app`, and runs with no access to your files except the
one chosen in the file dialog.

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
