<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# ADR 0005: No mlock; rely on encrypted swap

## Status

Accepted during 0.1.0 development

## Context

While a map is open, the CLI and the egui app hold the decrypted map, and
briefly the password and the key, in memory. If the system runs short of
memory it can write those pages to swap, and hibernation writes all memory to
disk. An unencrypted swap partition or hibernation image could then keep a
map on disk after the program exits.

`mlock` asks the kernel never to write chosen pages to swap. The memory plan
left open whether to lock the secret buffers or only document the risk.

What the programs already do:

- the password, the key and the decrypted JSON live in `Zeroizing` buffers,
  cleared when dropped;
- both programs clear every block of memory they free, with `zeroizing-alloc`;
- on Linux both turn off core dumps at start, which also keeps other
  programs of the same user from reading their memory;
- `to_json` writes into a buffer of exactly its final size, so it leaves no
  partial copies behind as it grows.

What `mlock` would face:

- **Argon2 does not fit.** Deriving the key uses 64 MiB of memory filled from
  the password. The usual limit for locked memory on Linux
  (`ulimit -l`, `RLIMIT_MEMLOCK`) is 8 MiB on current distributions, and
  often less; raising it needs root or a system setting.
- **The secrets are not in a few buffers.** The map passes through
  `serde_json`, the model's strings, the layout, egui's text and the file
  dialogs. Locking the two or three buffers we own would leave the rest
  swappable and suggest a protection that does not exist.
- **It does not cover hibernation.** Hibernation writes locked pages too.
- **It fails quietly.** Past the limit, `mlock` returns an error; the program
  would have to choose between refusing to open the map and going on without
  the protection.
- **It needs unsafe code or another crate**, while both crates forbid unsafe
  code.

## Decision

We decided not to lock memory. Instead, the documentation states plainly
that memory can reach swap and hibernation, and the
[hardening guide](../web/how-to/harden-your-computer.md) asks for full-disk
encryption, swap on zram or an encrypted disk, and no hibernation on an
unencrypted disk. These protect every page of every program, OpSecMap's
included.

The decision is revisited if the secrets come to live only in buffers the
project owns, small enough to fit the default limit.

### Alternatives Considered

| Alternative | Why it was rejected |
| :---------- | :------------------ |
| Lock the key, password and decrypted JSON buffers | Covers a few buffers out of many; Argon2's 64 MiB cannot be locked within the default limit. |
| Lock all memory with `mlockall` | Fails or needs root with the default limit, since the app alone uses far more than 8 MiB; it also stops the system from paging any part of the program. |
| Refuse to run when swap is unencrypted | Detecting encrypted swap reliably across systems is hard, and the program would refuse to work for reasons it cannot fix. |

## Consequences

* **Pros**:
  * No unsafe code, no new crate, and no failure mode that depends on a
    system limit.
  * The guide's advice protects every program, not only OpSecMap.
* **Cons**:
  * On a computer with unencrypted swap and memory pressure, parts of an open
    map can be written to disk. The guide and the security assessment say so.
* **Neutral / follow-up work**:
  * The independent review of the encryption can revisit this decision.

## References

* [Harden the computer that opens your maps](../web/how-to/harden-your-computer.md)
* [Security assessment](../security-assessment.md)
* [ADR 0002](0002-encrypt-map-files-with-argon2id-and-xchacha20-poly1305.md): the encryption and Argon2's 64 MiB
