# Dependencies

[`Cargo.toml`](Cargo.toml) declares the direct Rust dependencies;
[`Cargo.lock`](Cargo.lock) records the versions resolved for this checkout.

| Kind | Dependency | Declared constraint | Purpose |
| :--- | :--- | :--- | :--- |
| Runtime crate | `argon2` | `0.6`, default features off, `alloc` | Derives the encryption key from the map password (Argon2id). |
| Runtime crate | `chacha20poly1305` | `0.11`, default features off, `alloc` | Encrypts and authenticates map files (XChaCha20-Poly1305). |
| Runtime crate | `getrandom` | `0.4` | Random salt and nonce from the operating system. |
| CLI crate | `rpassword` | `7`, feature `cli` | Reads the map password from the terminal without echo. |
| CLI crate | `rustix` | `1`, features `std`, `process`; Linux, feature `cli` | Turns off core dumps at start (`PR_SET_DUMPABLE`). |
| CLI crate | `zeroizing-alloc` | `0.1`, feature `cli` | Global allocator, from 1Password, that clears every block when it is freed. No dependencies. |
| Runtime crate | `serde` | `1` | Serialization of the map file format. |
| Runtime crate | `serde_json` | `1` | Reading and writing the map file as JSON. |
| Runtime crate | `zeroize` | `1` | Clears passwords, keys and decrypted maps from memory. |
| Development crate | `proptest` | `1` | Property tests for validated identifiers. |
| Build toolchain | Rust and Cargo | Rust 1.88 declared in `Cargo.toml` | Build and test the crate. |

The `cli` feature, on by default, builds the `opsecmap` command and brings
the three CLI crates. A program that uses only the library turns it off with
`default-features = false`, as the egui app does.

### egui app

The app in [`app/`](app/README.md) has its own manifest and lock file, so none
of the following is a dependency of the library or the CLI.

| Kind | Dependency | Declared constraint | Purpose |
| :--- | :--- | :--- | :--- |
| Runtime crate | `eframe` | `0.38`, features `accesskit`, `clipboard`, `default_fonts`, `glow`, `wayland`, `x11` | Window, input, OpenGL drawing and egui itself; AccessKit exposes the widgets to screen readers. |
| Runtime crate | `egui` | `0.38`, feature `monochrome_emoji_fonts` | The same egui as eframe's, declared only to ship the symbol fonts (Noto Emoji, OFL-1.1; emoji-icon-font, MIT) the status icons need. |
| Runtime crate | `egui-rflow` | `0.2` | The graph canvas: pan, zoom, gliding nodes and the edges. Same maintainer, MIT, in [its own repository](https://github.com/onyks-os/egui-rflow); it depends only on `egui` 0.38, without default features. |
| Runtime crate | `opsecmap` | path `..` | The library: every rule and computation. |
| Runtime crate | `rfd` | `0.18` | The system's file dialogs for open, save and export: the XDG desktop portal on Linux. |
| Runtime crate | `rustix` | `1`, features `std`, `process` | Turns off core dumps at start on Linux (`PR_SET_DUMPABLE`); already in eframe's tree. |
| Runtime crate | `zeroize` | `1` | Clears passwords and decrypted maps; already in the library's tree. |
| Runtime crate | `zeroizing-alloc` | `0.1` | Global allocator, from 1Password, that clears every block when it is freed. No dependencies. |
| System libraries | OpenGL, xkbcommon, Wayland or X11 | Linux | Loaded at run time by the window. |
| Build toolchain | Rust 1.95 or later | `app/Cargo.toml` | egui 0.38 needs Rust 1.95. |
| Package runtime | `org.freedesktop.Platform` and `Sdk` `25.08`, `rust-stable` extension | `packaging/flatpak-app/` | The app's Flatpak, as for the CLI's. |

