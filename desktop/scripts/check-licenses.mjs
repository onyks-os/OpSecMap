// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
// Fails if any npm package in package-lock.json has a license outside the
// allowed list, all compatible with AGPL-3.0-or-later distribution.
import { readFileSync } from "node:fs";

const ALLOWED = new Set([
  "MIT",
  "ISC",
  "0BSD",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "Apache-2.0",
  // Weak copyleft, compatible with the GPL family: lightningcss, a build tool.
  "MPL-2.0",
  "Apache-2.0 OR MIT",
  "MIT OR Apache-2.0",
]);

const lock = JSON.parse(readFileSync(new URL("../package-lock.json", import.meta.url)));
const refused = Object.entries(lock.packages)
  .filter(([path]) => path !== "")
  .filter(([, pkg]) => !ALLOWED.has(pkg.license));

for (const [path, pkg] of refused) {
  console.error(`${path}: ${pkg.license ?? "no license"}`);
}
if (refused.length > 0) {
  process.exit(1);
}
console.log(`${Object.keys(lock.packages).length - 1} packages, all with allowed licenses`);
