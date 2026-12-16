# Dependencies

[`Cargo.toml`](Cargo.toml) declares the direct Rust dependencies;
[`Cargo.lock`](Cargo.lock) records the versions resolved for this checkout.

| Kind | Dependency | Declared constraint | Purpose |
| :--- | :--- | :--- | :--- |
| Runtime crate | `argon2` | `0.6`, default features off, `alloc` | Derives the encryption key from the map password (Argon2id). |
| Runtime crate | `chacha20poly1305` | `0.11`, default features off, `alloc` | Encrypts and authenticates map files (XChaCha20-Poly1305). |
| Runtime crate | `getrandom` | `0.4` | Random salt and nonce from the operating system. |
| Runtime crate | `rpassword` | `7` | Reads the map password from the terminal without echo. |
| Runtime crate | `serde` | `1` | Serialization of the map file format. |
| Runtime crate | `serde_json` | `1` | Reading and writing the map file as JSON. |
| Runtime crate | `zeroize` | `1` | Clears passwords, keys and decrypted maps from memory. |
| Development crate | `proptest` | `1` | Property tests for validated identifiers. |
| Build toolchain | Rust and Cargo | Rust 1.88 declared in `Cargo.toml` | Build and test the crate. |

### egui app

The app in [`app/`](app/README.md) has its own manifest and lock file, so none
of the following is a dependency of the library, the CLI or the preview.

| Kind | Dependency | Declared constraint | Purpose |
| :--- | :--- | :--- | :--- |
| Runtime crate | `eframe` | `0.38`, features `accesskit`, `clipboard`, `default_fonts`, `glow`, `wayland`, `x11` | Window, input, OpenGL drawing and egui itself; AccessKit exposes the widgets to screen readers. |
| Runtime crate | `opsecmap` | path `..` | The library: every rule and computation. |
| Runtime crate | `rfd` | `0.18` | The system's file dialogs for open, save and export: the XDG desktop portal on Linux. |
| Runtime crate | `rustix` | `1`, features `std`, `process` | Turns off core dumps at start on Linux (`PR_SET_DUMPABLE`); already in eframe's tree. |
| Runtime crate | `zeroize` | `1` | Clears passwords and decrypted maps; already in the library's tree. |
| Runtime crate | `zeroizing-alloc` | `0.1` | Global allocator, from 1Password, that clears every block when it is freed. No dependencies. |
| System libraries | OpenGL, xkbcommon, Wayland or X11 | Linux | Loaded at run time by the window. |
| Build toolchain | Rust 1.95 or later | `app/Cargo.toml` | egui 0.38 needs Rust 1.95. |
| Package runtime | `org.freedesktop.Platform` and `Sdk` `25.08`, `rust-stable` extension | `packaging/flatpak-app/` | The test Flatpak, as for the CLI's. |

### Desktop preview app

The preview app in [`desktop/`](desktop/README.md) has its own manifests and
lock files, so none of the following is a dependency of the library or the CLI.

| Kind | Dependency | Declared constraint | Purpose |
| :--- | :--- | :--- | :--- |
| Runtime crate | `tauri` | `2` | Window, web view and the commands the web view calls. |
| Build crate | `tauri-build` | `2` | Generates the app context from `tauri.conf.json` and the capabilities. |
| Runtime crate | `opsecmap` | path `../..` | The library: every rule and computation. |
| Runtime crate | `tauri-plugin-dialog` | `2.9` | The native open and save dialogs, called from Rust only; it brings `tauri-plugin-fs` and `rfd`. |
| Runtime crate | `zeroize` | `1` | Clears passwords received from the web view; already in the library's tree. |
| Runtime crate | `serde` | `1`, `derive` | Shapes the views sent to the web view; already in Tauri's tree. |
| Development crate | `serde_json` | `1` | Tests check the JSON the web view reads; already in Tauri's tree. |
| npm package | `@tauri-apps/api` | `^2.13.0` | Calls the app's commands from the web view. |
| npm development package | `@tauri-apps/cli` | `^2.13.1` | `tauri dev` and `tauri build`. |
| npm development package | `svelte` | `^5.61.1` | The interface components, compiled at build time. |
| npm development package | `vite` | `^8.4.4` | Development server and build of the web assets. |
| npm development package | `@sveltejs/vite-plugin-svelte` | `^7.3.3` | Compiles Svelte components in Vite. |
| System libraries | WebKitGTK 4.1, librsvg, libxdo, OpenSSL | Linux | The web view and its window. |
| Build toolchain | Rust 1.94 and Node.js 22.12 or later | `src-tauri/Cargo.toml`, `package.json` | Tauri 2.13 needs Rust 1.92, its dialog plugin 2.9 needs 1.94. |

Svelte is compiled away: the app ships about 65 KB of JavaScript of its own and
from Svelte, and no npm package runs outside the web view. The frontend tests
use Node's own test runner and the Svelte compiler already listed, nothing more.

The CLI example does not require an application service or database. Saving and
opening map files uses the Rust standard library for file access. The
encryption crates implement encrypted map files; see
[ADR 0002](docs/decisions/0002-encrypt-map-files-with-argon2id-and-xchacha20-poly1305.md).
`Cargo.toml` builds `argon2` and its `blake2` dependency optimized in debug
builds too, so tests that derive a key stay fast. Cargo may
contact its configured registry to resolve or download build dependencies; use
`cargo test --offline` when the dependencies are already cached.

Before adding a dependency, document why it is needed, review its maintenance
and license, and update this inventory. Automated dependency and vulnerability
checks are configured in the repository workflows, but a passing workflow is
not a substitute for reviewing the dependency's use in this project.
