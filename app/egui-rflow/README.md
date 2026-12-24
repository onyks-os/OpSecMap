<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# egui-rflow

A canvas for node graphs in [egui](https://github.com/emilk/egui), built on
`egui::Scene`. It depends only on egui.

- **Pan and zoom**: drag the background to move; Ctrl with the scroll wheel,
  or a pinch, zooms around the pointer. A toolbar zooms out, zooms in, shows
  the zoom and fits the content; Tab reaches every button.
- **Gliding views**: zooming and fitting glide instead of jumping, and the
  view follows the content when it grows.
- **Gliding nodes**: `Motion` remembers where each node was drawn. When the
  layout changes, a moved node glides to its new place and a new one fades
  in.
- **Respects the user**: with egui's animations off
  (`Style::animation_time` at zero), everything moves at once.
- **Dotted background** that moves with the content, so panning is visible
  over empty space.

The crate draws no nodes itself: give it the place of each node, from any
layout, and draw them where it says. The example in the crate's
documentation (`cargo doc -p egui-rflow --open`) shows the whole loop.

## Status

It was written for [OpSecMap](../README.md)'s desktop app and lives in its
repository while its API settles. It is not on crates.io yet. Same license
as OpSecMap: AGPL-3.0-or-later.
