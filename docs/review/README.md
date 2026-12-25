<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: AGPL-3.0-or-later
-->

# Review package: the encryption of map files

This page is for someone reviewing OpSecMap's encryption independently. No such
review has happened yet, and until one does the project asks users to keep to
fictional maps. The cryptographic core is one file of under 500 lines, tests
included.

**How the code was made.** Since December 2026 an AI assistant writes the code,
tests and documentation under the maintainer's direction. The project's
[self-review](../crypto-review.md) is not independent evidence. Please treat
comments and documents as claims to check.

## Scope

| Part | File | What to look for |
| :--- | :--- | :--- |
| **Format and cryptography** | `src/crypto.rs` | The whole design and its use of the crates |
| **Reading and writing files** | `src/storage.rs` | Size limit, temporary file, atomic replacement |
| **Parsing decrypted data** | `src/persistence.rs` | Behavior on hostile JSON |
| **Passwords, command line** | `src/cli/password.rs`, `src/cli/session.rs` | Entry, comparison, lifetime |
| **Passwords, desktop app** | `app/src/secret.rs`, `app/src/files.rs` | Entry, lifetime, copies made by egui |
| **Process hardening** | `src/main.rs`, `app/src/main.rs` | Clearing allocator, core dumps |

Out of scope: the evaluator, the graph, the internals of the cryptographic
crates, and an attacker with root or control of the computer.

If time is short, review `src/crypto.rs` against the
[format specification](../encrypted-format.md) first.

## Design in brief

```text
key  = Argon2id(password, salt; v0x13, 64 MiB, 3 iterations, parallelism 1) -> 32 bytes
file = header || XChaCha20-Poly1305(key, nonce, map JSON, associated data = header)
header (49 bytes) = "OPSECMAP" || version 1 || salt (16) || nonce (24)
```

The salt and nonce are new and random at every save. The parameters are fixed
by the version byte and never read from the file.
[ADR 0002](../decisions/0002-encrypt-map-files-with-argon2id-and-xchacha20-poly1305.md)
gives the reasons, and the
[threat model](../security-assessment.md#threat-model-for-encrypted-map-files)
says which attackers it is meant to stop.

## Test vector

Produced by libsodium from the specification alone, with
`tests/manual/libsodium.py`. The Rust tests must match it byte for byte.

| Field | Value |
| :--- | :--- |
| Password | `correct horse battery staple` (ASCII, no newline) |
| Salt | `000102030405060708090a0b0c0d0e0f` |
| Nonce | `101112131415161718191a1b1c1d1e1f2021222324252627` |
| Key | `0d1a3c6523c8f06e4e0af9c515aa5b5448cfebd6838f2d52c3d8b6ef8ddc3c2e` |
| Plaintext | 174 bytes of JSON, `PLAINTEXT` in the script |
| File | `src/testdata/encrypted-v1.opsecmap`, 239 bytes |

The whole file, in hexadecimal:

```text
4f505345434d415001000102030405060708090a0b0c0d0e0f10111213141516
1718191a1b1c1d1e1f2021222324252627303385008a44169c75a1934a1386a2
8ab2e8b726e87cc8a10097cd66f2b07191894dea0b52ab9d05b4b002fbaaf890
decd12eca850c9d3156dd2fc3ec1b433e599c18dee228dd1e5c85b5ea7d24a6e
a89d1b972505a7161a56a6f1dd741795d3be359bb3c9c2e3fd6fb4eb6157fa2e
4cac00d517f726a8ba66d0b02a2531f454aa5f5516d706c29cce03638e352dc1
2516458c727048f19b1d43ddd1cebd60e2b6f2ff418ae573095ba8e46ad5e1eb
c328c918bda2d9325dc766d1765cdb
```

Changing any byte must make decryption fail.

## Questions

**Design**

1. Are 64 MiB and 3 iterations a sound choice for an offline attacker with
   graphics cards, given that the file may sit in a cloud folder for years?
2. Is it right to refuse only an empty password, or should the programs measure
   strength?
3. XChaCha20-Poly1305 is not key-committing: someone can build one file that
   opens under two passwords. We see no harm for a file opened by its owner. Is
   that correct?
4. Rollback to an older file is documented and not detected. Is documenting it
   enough?
5. Should passwords be normalized (Unicode NFC) before key derivation? Changing
   this later needs a new format version.

**Implementation**

6. Can any path reuse a nonce with the same key, or call `seal` with fixed
   values outside the tests?
7. Do `argon2` and `chacha20poly1305`, with the features enabled here, clear
   their working memory and key state? If not, does the clearing allocator
   cover what is left?
8. Can `decrypt` or `from_json` be made to panic, or to use memory or time out
   of proportion to the 1 MiB limit?
9. Do error messages or timing reveal more than "wrong password or damaged
   file"?
10. Which copies of the password does egui's text field make, and does closing
    the dialog free all of them?

## Reproduce the checks

```sh
cargo test --lib crypto                     # vector, tampering, truncation
make fuzz                                   # property tests on arbitrary input
python3 tests/manual/libsodium.py vector    # rewrites the vector; needs PyNaCl
git diff --exit-code src/testdata           # the vector has not changed
```

The [self-review](../crypto-review.md) lists every check with the test that
covers it, and the findings already known.

## Reporting

Send vulnerabilities privately, as [SECURITY.md](../../SECURITY.md) says. Other
remarks can be public issues. Please name the commit you reviewed. With your
consent, the report will be published here unedited, with the project's answers
beside it.

## Where the project can ask for a review

For the maintainer. Checked on 2026-12-25; confirm before applying.

| Programme | What its pages say | Fit |
| :--- | :--- | :--- |
| [OTF Security Lab](https://www.opentech.fund/labs/security-lab/) | Free audits; projects it does not fund may apply if they are [relevant to internet freedom](https://docs.opentech.fund/otf-application-guidebook/our-labs/security-lab). Online form. | Best first try. The case to make is account recovery for people at risk, such as journalists. |
| [OSTIF](https://ostif.org/get-an-audit/) | Organizes audits and helps find sponsors; initial audits range from $30k to $200k. Intake form. | Unlikely without a sponsor at this size. |
| [NLnet](https://nlnet.nl/news/2026/20261103-call.html) | Grants; next deadline 2027-01-03. Work that is [mostly generated by a language model is not eligible](https://nlnet.nl/news/2026/20260903-call.html). | Probably not eligible, because of how the code is written. Ask before applying, and say so openly. |
