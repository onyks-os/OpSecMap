# OpSecMap Development Roadmap

This document describes the near-term product direction for OpSecMap. It is not a
release-date commitment; proposed work beyond these milestones is tracked in
[GitHub Issues](https://github.com/onyks-os/OpSecMap/issues).

## Current capabilities

- Validated resource and route identifiers.
- Resource creation, insertion, lookup and renaming.
- Route construction with a target and a non-empty set of unique prerequisites.
- Route storage and reference checks against the resources in the map.
- In-memory scenarios with initially available and excluded resources.
- Evaluation of AND prerequisites, alternative routes, chains and cycles, with
  initial or route-based evidence for accessible resources.
- Blocked-route records with the missing prerequisites for unresolved targets.
- Per-resource documentation coverage, kept separate from accessibility.
- Removal of routes and resources without leaving dangling references.
- A command-line interface that builds a map from commands on standard input,
  evaluates scenarios and lists the map as reusable commands.
- Saving a map to a versioned JSON file and opening it again (`save`, `open`),
  with every rule of the map applied while reading and a size limit.
- Password-encrypted map files (Argon2id and XChaCha20-Poly1305): `save`
  encrypts, `export` writes plain JSON, `open` reads both.
- Automated checks for the implemented domain invariants.

## Desktop app

- The graph drawn from the library's layout, edited directly: click to change
  a role, drag to connect, right-click for the rest, templates to start from.
- Scenarios evaluated as you change them, with each status in color, icon and
  text.
- Encrypted save and open, plain JSON and SVG export, undo and redo, search,
  and keyboard shortcuts.
- Memory hygiene: passwords and decrypted maps cleared, freed memory cleared,
  no core dumps.

## Next

| Item | Description |
| :--- | :---------- |
| Release 0.1.0 | Signed packages for Linux (Flatpak, deb, rpm, Arch) and the crate, built reproducibly. |
| 0.2: a sharper graph | Text and lines drawn at the real screen size at every zoom, instead of scaled after drawing, so the graph stays crisp; fewer cut labels. Done in egui-rflow. |
| Independent review | A review of the encrypted format and its implementation, before real maps are recommended. |
| More platforms | Windows and macOS builds of the desktop app. |

## Explicitly out of scope

- Storing passwords, private keys or recovery-code values.
- Automatically executing or verifying provider recovery procedures.
- Treating account accessibility as proof of confidentiality or data integrity.
- Assigning an opaque global security score.

## How to influence the roadmap

Open an issue describing the use case you are blocked on. Roadmap items are
prioritized by user impact and alignment with the documented architecture, not by
request order.
