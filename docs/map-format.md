<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# OpSecMap — map file format

**Status:** in development. This page specifies versions 1 and 2 of the
plain-text file that holds a dependency map. The library reads and writes both;
the CLI's `export` command writes them and `open` reads them.

Version 2 adds the groups of things kept together and the scenario. A map with
neither is still written as version 1, which OpSecMap 0.1.0 also reads.

`save` encrypts this same JSON into the format specified in
[encrypted-format.md](encrypted-format.md), and `open` recognizes both.

> **The file is plain text and is not encrypted.** Anyone who obtains a copy can
> read every resource, route and coverage level in it. Use `save` for a map you
> keep, and `export` only when you need to read or process the JSON; never store
> passwords, recovery codes or a real personal map in this format.

## Example

```json
{
  "format": "opsecmap-map",
  "version": 1,
  "resources": [
    { "id": "email", "label": "Test email", "coverage": "complete" },
    { "id": "phone", "label": "Test phone", "coverage": "unknown" }
  ],
  "routes": [
    {
      "id": "email-login",
      "label": "Email login",
      "target": "email",
      "prerequisites": ["phone"]
    }
  ]
}
```

The example is compacted for readability. OpSecMap writes each field on its own
line, indented by two spaces.

A version 2 file has two more fields:

```json
{
  "format": "opsecmap-map",
  "version": 2,
  "resources": [ … ],
  "routes": [ … ],
  "groups": [
    { "name": "Test bag", "members": ["phone", "id-document"] }
  ],
  "scenario": {
    "available": ["id-document"],
    "lost": ["phone"]
  }
}
```

## Fields

| Field | Type | Rule |
| :--- | :--- | :--- |
| `format` | string | Always `"opsecmap-map"`. |
| `version` | integer | `1`, or `2` for a file with `groups` and `scenario`. |
| `resources` | array | In map order. Each element has `id`, `label` and `coverage`. |
| `coverage` | string | `"unknown"`, `"incomplete"` or `"complete"`. |
| `routes` | array | In map order. Each element has `id`, `label`, `target` and `prerequisites`. |
| `prerequisites` | array of strings | Not empty, no duplicates; each ID must name a resource in `resources`. |
| `groups` | array | Version 2 only. In map order. Each element has `name`, unique and not blank, and `members`: resource IDs, not empty, no duplicates. |
| `scenario` | object | Version 2 only. `available` holds the IDs of the resources available at the start, `lost` those that are lost. Either may be empty; no ID appears twice. |

## Rules

- Every field of the file's version is required, including `"coverage": "unknown"`. Unknown fields
  are rejected, so a misspelled field name is an error rather than being
  silently ignored.
- Identifiers and labels follow the rules of the map model: neither may be empty
  or contain only whitespace, resource IDs and route IDs are each unique, and a
  route's `target` must name a resource.
- Every resource is added to the map before any route, so a route may refer to
  any resource in `resources`, wherever it appears in the list. OpSecMap writes
  `routes` after `resources`; when reading, the order of the fields does not
  matter.
- `format` and `version` are checked first. A file with another version is
  reported as unsupported, even if its other fields differ.
- The same map and scenario always produce the same bytes, so two saved maps can be
  compared with `diff`.
