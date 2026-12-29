<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The documentation is online at <https://onyks-os.github.io/opsecmap/>, and
  each release updates it.
- A warning for routes that go in a circle: they need something that only the
  account they recover can give back, such as a recovery email that is itself
  recovered through the main one. The app marks them in the graph and in the
  result, even while everything works; the `evaluate` command prints them.
  In the library: `circular_routes`.
- **If you lost one more thing**, in the app's result: for each thing you have,
  what you would lose with it. The tooltip of any resource says it too. In the
  library: `losses` and `lost_with`.
- Two guided examples to try before drawing a map, on the start screen and under
  **File** › **Open an example**: a phone that holds both the authenticator and
  the email app, and two emails that can only recover each other.
- **What to do**, in the app: a checklist in plain words of what to add so that
  one loss does not lock you out. `evaluate` prints it as `To do` lines. In the
  library: `suggestions`.
- **Customer support** as a way in, from the right click on an account: its own
  resource, so that you can write what they ask for and see what happens if they
  refuse.
- The start screen and the save dialog also say that the encryption has no
  independent review yet, and to use made-up maps only.
- **Export emergency sheet…**, in the app: a page to print that says, for each
  thing you have, what to do if you lose it, step by step, with the other ways
  to try and what has no way back. In the library: `recovery_plan`.
- **Kept together**, in the app: name what one theft or fire would take at once,
  such as the phone and the ID in one bag. The result says what else goes with
  it, and one click loses all of it. In the CLI: `group` and `remove group`. In
  the library: `Group` and `group_losses`.
- The scenario is saved with the map and comes back when you open it.
- Closing the window with unsaved changes asks first, and can save them.
- The graph shows which routes the scenario closes, with a dashed outline and a
  faint arrow; the tooltip says what is missing.
- The app's side panel can be reduced to a strip, with its button, Ctrl+B or by
  dragging its edge. A map shown whole then grows into the space.

### Changed

- The graph's text is sharp at every zoom, and shows more: a route's name has
  two rows instead of 18 letters, and names are cut only where the box ends.
  The exported SVG picture follows.
- The file format has a version 2, for maps with groups or a scenario. Version 1
  files still open, and a map without either is still written as version 1.
  OpSecMap 0.1.0 cannot open version 2 files.
- Arrows go around the boxes in their way instead of behind them. In the
  library, `Edge` has a new field `via`, with the places kept for it.
- The app's side panel starts with the scenario and the result, shows names
  instead of IDs, which appear on hover, and fits its width.
- The layout of a map with 500 resources takes half a millisecond instead of
  34, and the undo history a third of the memory.

### Fixed

- The icons in the exported SVG picture are shapes: a viewer without the right
  font showed some of them empty.
- The automatic check of a published release failed on a correct release: given a
  relative folder, it looked for the crate in the wrong place.

## [0.1.0] - 2026-12-28

The first release: the `opsecmap` command and library, and a desktop app for
Linux. The encryption has not been independently reviewed yet: use fictional
maps.

### Added

- The desktop app's Flatpak is part of releases, signed and with its own SBOM
  like the other packages.
- A package for an independent review of the encryption, in `docs/review/`:
  scope, design, a full test vector and the questions to answer. The security
  assessment now covers the desktop app and quantum computers.
- Find in the desktop app: **Edit** › **Find…** (Ctrl+F) searches resources
  and routes by name or ID, and the view glides to each match. The keys +, −
  and 0 zoom the graph.
- The desktop app exports the graph as an SVG picture (**File** › **Export
  picture as SVG…**), drawn like the screen in the light palette, after a
  warning that the picture is not encrypted.
- Keyboard shortcuts in the desktop app: Ctrl+N, Ctrl+O and Ctrl+S for the
  File menu, Delete to remove the node that has focus, and F to show the whole
  map. Menus show each item's keys.
- The desktop app can undo and redo changes to the map, up to the last 100,
  from the new **Edit** menu or with Ctrl+Z and Ctrl+Y (or Ctrl+Shift+Z).
  Undoing back to the saved map clears the unsaved mark. `DependencyMap`,
  `Resource` and `Route` are now `Clone`.
- ADR 0005: OpSecMap does not lock its memory with `mlock`, and relies on
  encrypted swap instead, as the hardening guide explains.
- The CLI clears all freed memory, with the same allocator as the egui app,
  and on Linux turns off core dumps at start, which also keeps other programs
  of the same user from reading its memory. A test checks that its `/proc`
  entry belongs to root once it runs.
- A `cli` feature, on by default, for the command and its three crates
  (`rpassword`, `rustix`, `zeroizing-alloc`): a program that uses only the
  library turns it off with `default-features = false`, as the egui app now
  does.
- Initial project scaffold generated from
  [TemplateRepository](https://github.com/onyks-os/TemplateRepository).
- Validated resource and route identifiers.
- Resource storage, lookup, insertion and renaming through `DependencyMap`.
- Access and recovery routes with non-empty, unique prerequisite sets.
- Route storage and reference checks in the dependency map.
- In-memory scenarios and fixed-point access evaluation with origin evidence.
- Blocked-route diagnostics with missing prerequisites for unresolved targets.
- Per-resource documentation coverage (`Unknown`, `Incomplete`, `Complete`),
  set through `DependencyMap::set_coverage` and snapshotted in each evaluation.
- A command interpreter on standard input: `resource`, `route`, `coverage`,
  `evaluate`, `remove`, `list`, `help` and `quit`, usable interactively or with a
  file of commands. Failed commands are reported with their line number and
  leave the map unchanged.
- `DependencyMap::remove_route` and `remove_resource`; a resource still used by a
  route is refused with `MapError::ResourceInUse`.
- `--demo` and `--help` options, and an example command file in `tests/fixtures/`.
- The specification of the map file format, version 1, in `docs/map-format.md`,
  and the library functions `to_json` and `from_json` that write and read it.
  Reading applies every rule of the map model and reports a typed
  `MapFileError`.
- `save <path>` and `open <path>` CLI commands. `save` writes the map through a
  temporary file renamed into place, so a failed save keeps the previous file;
  `open` refuses files larger than 1 MiB and replaces the map in use only after
  the whole file has been validated. `--demo` writes its map to a temporary
  file and reopens it before evaluating the scenarios.
- The specification of an encrypted map file format (Argon2id and
  XChaCha20-Poly1305) in `docs/encrypted-format.md`, its decision record (ADR
  0002) and a threat model. The runtime dependencies `argon2`,
  `chacha20poly1305`, `getrandom`, `rpassword` and `zeroize` are added for it.
- Encrypted map files. The library functions `encrypt`, `decrypt` and
  `is_encrypted` implement the format with a `CryptoError` for each failure.
  `save` now asks for a new password twice and writes an encrypted file; it
  checks that the destination can be written before asking. `open` recognizes
  an encrypted file, asks for its password after the size and header checks,
  and leaves the map unchanged on a wrong password or a modified file. The
  password is read from the terminal with echo off, or from `OPSECMAP_PASSWORD`
  for tests. `export <path>` writes the plain JSON that `save` used to write,
  and `--demo` uses it.
- Checks of the encryption: a test vector written by libsodium, an
  implementation independent of the crates OpSecMap uses, which the key
  derivation, the encryption and the decryption must match byte for byte;
  property tests of `decrypt` and `from_json` on arbitrary input; an exhaustive
  test that changing any byte of an encrypted file is refused; scripts in
  `tests/manual/` that check password entry in a real terminal and decrypt a
  saved file with libsodium; and a self-review checklist in
  `docs/crypto-review.md`.
- ADR 0003, which plans a Tauri preview desktop app for testers and then an
  egui desktop app, and a how-to guide on hardening the computer that opens
  maps: disk encryption, swap, crash dumps and hardened_malloc.
- A graph layout for the planned desktop apps. `layout` places every resource
  and route of a map in layers and columns (`Layout`, `PlacedNode`), with
  routes as nodes of their own between their prerequisites and their target
  (`Node`, `Edge`). Every edge goes down except those that close a cycle,
  which are marked as reversed. Within each layer nodes are reordered by the
  mean position of their neighbours to reduce crossing edges, and the same map
  always gives the same layout.
- `Evaluation::status`, which gives a resource's `ResourceStatus` (excluded,
  available at start, accessible via a route, not accessible, or
  undetermined), so every frontend shows the same status as the CLI.
- Map file reading and writing in the library (`read_map_file`,
  `write_map_file`, `check_writable`, `into_text`, `StorageError`,
  `MAX_FILE_BYTES`), moved from the CLI so every frontend shares the 1 MiB
  limit and the atomic write.
- The skeleton of the desktop preview app in `desktop/` (Tauri 2 and Svelte 5),
  with a preview banner, a strict Content Security Policy, no permissions
  beyond its own commands. It has its own lock files and a CI job that audits
  and license-checks its npm packages, tests it and builds it.
- Editing and evaluating a map in the desktop preview: resources, routes and
  documentation coverage can be added, changed and removed, and a scenario
  evaluated. Every command validates with the library and returns the whole
  map with its layout, or the library's error message; statuses come from
  `Evaluation::status`, so the app and the CLI give the same answer.
- Opening, saving and exporting maps in the desktop preview. The native file
  dialogs run in Rust, so the web view never sees a path or a file's bytes; an
  encrypted file waits in Rust until its password arrives, and passwords are
  moved into buffers cleared on drop as soon as they leave the web view. Files
  are the same as the CLI's, in both directions.
- The desktop preview's interface: the map drawn as a graph from the library's
  layout, with routes as their own nodes so that prerequisites needed together
  and alternative routes stay visible; tables that hold the same information
  and work from the keyboard; statuses with an icon and a text, never color
  alone. Frontend tests check the drawing and that a label written as HTML is
  shown as text.
- A Debian package of the preview, built by CI for testers, the guide
  "Try the desktop preview", and an issue form for preview feedback.
- The egui desktop app in `app/`, in development: the map edited through the
  library with tables and forms, a scenario chosen per resource, and the
  result as text with an icon for each status. It has its own lock file and
  CI job; eframe uses the OpenGL backend and cannot open URLs.
- The egui app's graph, drawn from the library's layout: routes are their own
  nodes, a dashed arrow closes a cycle, every status has an icon and a text,
  and a click on a resource changes its role in the scenario.
- The egui app's File menu: open, save encrypted and export, with the same
  files and checks as the CLI, and a warning before unsaved changes are lost.
- Password fields in the egui app built on `SecretText`, a buffer that never
  moves and is cleared when the dialog closes, together with egui's own state
  for the field.
- In the egui app, an allocator that clears memory when it is freed, and core
  dumps turned off at start on Linux.
- A Flatpak of the egui app, built by CI for testers with no file or network
  permission, and the guide "Try the desktop app". The feedback form now
  covers both the app and the preview.
- The egui app's graph on a canvas that pans and zooms: drag the background,
  Ctrl+scroll or pinch, or use the zoom and Fit buttons. View changes glide
  unless animations are off, a new map is fitted in view, and a node added
  out of view brings the view to it. Hovering a node highlights its edges.
- Editing the map on the egui app's graph: double-click the background to add
  a resource, named and given an ID from its name; drag from one resource to
  another to add a route, or onto a route to add a prerequisite; right-click
  a node to rename it, set its role or documentation, drop a prerequisite or
  remove it; F2 renames the focused node.
- The egui app's side forms ask for a name, not an ID: the ID is made from
  the name and shown in grey before adding, and can still be typed. A route
  needs only what it reaches and what it needs; its name is made from them.
  The forms and the routes table show names, with IDs on hover.
- Starter templates in the egui app: an empty map shows the common accounts
  and devices (email, bank, cloud, password manager, authenticator app,
  phone number) as buttons, and the new Add menu has them all. Each one adds
  a resource with its usual routes and what they need; templates share the
  resources they have in common, and never change what is already there.
- Nodes on the egui app's graph glide to their new place when the map
  changes, and new ones fade in, unless animations are off.
- A dark and a light theme for the egui app, following the system, with
  status colors checked for contrast on both.
- A source-only README with badges, example usage, and an AI-use disclosure.
- Unit tests for resource, map and route invariants.
- A project logo in the README.

### Changed

- The README is shorter, opens with screenshots of the desktop app in light
  and dark mode, and points to the documentation for details; the roadmap and
  the documentation's home page describe the app as it is now.
- The desktop app uses egui-rflow 0.2, which now draws the graph's edges.
- `to_json` writes into a buffer of exactly the text's size, measured first,
  so the buffer never grows and leaves no partial copies of the map in freed
  memory. Its signature is unchanged.
- The egui app's graph canvas is now its own crate,
  [egui-rflow](https://github.com/onyks-os/egui-rflow), in its own repository
  under the MIT license. It depends only on egui and documents its API with a
  tested example; the app uses version 0.1 from crates.io.
- `serde_json` 1.0.157 and `serde` 1.0.230: fix RUSTSEC-2026-0649, -0650
  and -0659, and replace a yanked `serde` release. OpSecMap reads map files
  into its own record types, never into `Value` or `RawValue`, so it was not
  exposed; the update clears the audit.
- The minimum supported Rust version is now 1.88, required by current
  development dependencies. Cargo resolves dependency versions compatible with
  it, and CI tests it explicitly.
- Without arguments the CLI now reads commands from standard input; the
  demonstration moved to `--demo`. It evaluates two scenarios and prints each
  resource's status, including documentation coverage, and every blocked route
  with its missing prerequisites. Unknown arguments exit with code `2`.
- Public error types implement `Display` and `std::error::Error`, and the model
  and evaluation types implement `Debug`. `ScenarioError` is now exported.
- `MapError::DuplicateId`, `NotFound` and `DuplicateRouteId` carry the offending
  ID; a blank resource label returns `ResourceError::EmptyLabel`.
- `DependencyMap::empty` is renamed `is_empty`. `AccessEvidence` and
  `BlockedRoute` can no longer be constructed outside the evaluator.
- Public documentation now distinguishes the current example and Rust model from
  planned CLI input, persistence, encryption and graphical presentation.
- Clarified current capabilities, release status, and limitations across the
  README and documentation site.
- Replaced template security, dependency, and release-verification claims with
  descriptions of the current source tree and planned release workflow.
- Governance, security and contribution policies, issue and pull request
  templates, and CODEOWNERS describe a single-maintainer project with a CLI that
  reads untrusted command input.
- The Flatpak app ID is now `io.github.onyks_os.OpSecMap`, matching the
  repository owner.

### Removed

- The Tauri desktop preview in `desktop/`, with its CI job, Dependabot
  entries, `.deb` test build and guide: the egui app does everything it did
  and also clears secrets from memory (ADR 0004). The feedback form now covers
  the egui app only.
- The stale-issue workflow, which would close unanswered reports on a project
  with one maintainer.
- `.env.example`, which documented an environment variable the program never
  read, and the tracked editor settings.

### Fixed

- The CLI's Flatpak could not reach any file, so `save` reported success and
  the map was lost on exit. It can now use the folder `Documents/OpSecMap`, and
  keeps what is saved elsewhere in the home folder in its own data folder.
- The CLI no longer panics when the program reading its output closes the pipe,
  as in `opsecmap --demo | head`. It stops quietly with exit code `1`, because
  the commands left did not run.
- The published crate holds only the source, README, changelog, security policy
  and license. It also carried packaging files, scripts, and integration tests
  that could not compile without their fixtures.
- The documentation says everywhere that fictional maps are recommended until
  the encryption is independently reviewed; some pages said until the first
  release.
- The packaging, crates.io and rebuild workflows would have waited 45 minutes and
  failed at the first release: `scripts/release-wait.sh` never recognised a
  release with more than one asset.
- The egui app's side panel no longer widens with long rows and squeezes the
  graph; the rows scroll sideways instead.
- The egui app's status icons and warning sign showed as empty boxes: egui
  0.38 no longer ships symbol fonts by default. The app turns them on and
  uses only icons those fonts have, and a test checks every icon.

- `make fuzz`, and the weekly fuzzing workflow, ran no tests: its name filter
  matched none. It now runs the property tests of the library and of the CLI
  parser, including new properties for arbitrary command lines.
- The dependency audit failed after a clean audit whenever it could not publish
  a check run, as on Dependabot pull requests; it now runs `cargo audit`
  directly. Dependency review rejected an invalid license identifier.
- The DCO check failed on every Dependabot pull request; bot commits are now
  exempt from sign-off.
- The egui app's D-Bus library `zbus` is updated to 5.19.1, past
  `RUSTSEC-2026-0724`: one message with an unknown header field could cut the
  app off from D-Bus. `rustix` is updated to 1.1.7 in both lockfiles.
- The test-only dependency `rustix` is updated to 1.1.6, past the unsound
  `RUSTSEC-2026-0486`.
- The Flatpak package's sandbox check failed in CI, which cannot run
  `rofiles-fuse`.
- The weekly release verification no longer fails while no release exists.

[Unreleased]: https://github.com/onyks-os/OpSecMap/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/onyks-os/OpSecMap/releases/tag/v0.1.0
