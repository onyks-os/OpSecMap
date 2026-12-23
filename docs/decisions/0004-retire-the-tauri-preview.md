<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# ADR 0004: Retire the Tauri preview

## Status

Accepted during 0.1.0 development

## Context

[ADR 0003](0003-a-tauri-preview-first-then-an-egui-desktop-app.md) planned two
graphical apps: a Tauri preview for testers with fictional maps, then an egui
app for real maps. It left open whether the preview stays once the egui app
exists.

The egui app in `app/` now does everything the preview did: it draws the graph
from the library's layout, edits the map, evaluates scenarios as they change,
and opens, saves and exports the same files as the command line. It also clears
passwords and decrypted maps from memory, which a web view cannot do, and CI
builds a Flatpak of it for testers.

Keeping the preview meant maintaining a second interface, an npm toolchain,
WebKitGTK and about 400 more crates under the dependency, licensing and CI
policies, for an app that could never hold a real map.

## Decision

We decided to remove the Tauri preview: the `desktop/` directory, its CI job,
its Dependabot entries, its `.deb` test build and its guide. The egui app is the
only graphical interface. The feedback form now covers the egui app.

The rest of ADR 0003 stands: the egui app, the requirements it must meet, and
the reasons for not running OpSecMap in a browser.

### Alternatives Considered

| Alternative | Why it was rejected |
| :---------- | :------------------ |
| Keep the preview for testers | It duplicates the egui app, which testers can now install, and it costs the most to maintain. |
| Keep it unmaintained in the repository | Its dependencies would collect advisories, and readers would not know which app to use. |

## Consequences

* **Pros**:
  * One graphical interface to maintain and test.
  * No npm toolchain, web view or Tauri crates in the repository.
* **Cons**:
  * Testers who installed the preview must move to the egui app's Flatpak.
  * The web view's look is gone; the egui app is plainer.
* **Neutral / follow-up work**:
  * The preview's code stays in the Git history, up to commit `540f848`.

## References

* [ADR 0003](0003-a-tauri-preview-first-then-an-egui-desktop-app.md)
* [Try the desktop app](../web/how-to/try-the-desktop-app.md)
