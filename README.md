<p align="center">
  <img src="assets/opsecmap-mark.svg" alt="OpSecMap logo: two access routes leading to one resource" width="96" height="96">
</p>

<h1 align="center">OpSecMap</h1>

<p align="center"><strong>If you lost your phone today, could you still get into your email?</strong><br>
Map how your accounts depend on each other, and see what you can still reach after a loss.</p>

<p align="center">
  <a href="https://github.com/onyks-os/OpSecMap/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/onyks-os/OpSecMap/ci.yml?branch=main&style=for-the-badge&logo=github" alt="CI status"></a>
  <img src="https://img.shields.io/badge/status-preview-6b7280?style=for-the-badge" alt="Preview">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-green?style=for-the-badge" alt="AGPL-3.0-or-later license"></a>
</p>

<p align="center">
  <img src="docs/web/assets/demo.gif" width="860" alt="Animation of a fictional map with the ways into one email account. The phone is lost, and the email still opens with a new SIM or a printed backup code. The ID is stolen too: only the backup code is left. Without the code, the email is locked out, although the password is still there.">
</p>

<p align="center"><em>The desktop app on a fictional map. Green is within reach; red and dashed is closed or lost.</em></p>

## What it does

- **Map your accounts and devices** as resources, and the ways into each one as routes. A route can need several things at once (password manager **and** phone); several routes to the same account are alternatives.
- **Ask "what if"**: mark what you still have and what you lost, and every resource turns green, red or yellow. A blocked route lists exactly what it is missing.
- **Get a checklist, not only a graph**: "Add a second way into Email account. Losing Phone locks you out." Plain words, the most urgent first.
- **Find the weak points** while everything still works: what you would lose together with each thing you have, and recovery routes that go in a circle, such as a recovery email that depends on the account it should recover.
- **Plan for a stolen bag**: note what is kept together, and see what one theft or fire would really cost.
- **Print an emergency sheet**: for each thing you could lose, the steps to get back in, readable when the computer is what you lost.
- **Start in minutes** from templates for common accounts and devices (email, bank, phone, password manager…), then rename and adjust.
- **Keep it private**: maps are saved encrypted with a password (Argon2id + XChaCha20-Poly1305). Nothing leaves your computer.

It describes the routes you wrote down. It does not contact providers or check that a recovery would really be accepted.

> [!WARNING]
> **Preview: use fictional maps.** The encryption has not been independently reviewed yet, and a lost password is a lost map: there is no recovery.

## Try it

**Desktop app (Linux):** download `opsecmap-app-0.1.0.flatpak` from the [latest release](https://github.com/onyks-os/OpSecMap/releases/latest) and follow [Try the desktop app](docs/web/how-to/try-the-desktop-app.md). Start with the example **You lose your phone**: it takes less than a minute. Ctrl+Z undoes, Ctrl+F finds, right-click does the rest.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/web/assets/app-dark.png">
  <img src="docs/web/assets/app-light.png" alt="The OpSecMap desktop app: the scenario and its result on the left, and on the right a graph of an email and a bank account with the phone marked as lost. The email and the bank stay reachable through other routes; the authenticator app is marked undetermined.">
</picture>

<p align="center"><em>A fictional map after losing the phone: email and bank are still reachable (green) through other routes; the phone is lost (red).</em></p>

**Command line**: a `.deb`, `.rpm`, Arch package or Flatpak from the same release, or with Rust 1.88 or later:

```sh
cargo install opsecmap
opsecmap --demo
```

```text
Scenario: Phone lost
email (Test email): accessible via email-recovery
phone (Test phone): excluded by the scenario
```

The [CLI reference](docs/web/reference/cli.md) lists every command.

## How it works

```text
password manager + phone ── login ────┐
                                      ├── email account
offline recovery sheet ── recovery ───┘
```

Login needs **both** the password manager and the phone; recovery is an alternative. Starting from what you still have, the evaluator applies every route it can, again and again, until nothing new becomes reachable. A cycle alone never creates access, and routes that only work in a circle get a warning. The [architecture](docs/architecture.md) explains the model and its limits.

## Documentation

Read the guides at [onyks-os.github.io/opsecmap](https://onyks-os.github.io/opsecmap/), or here:

| | |
| :--- | :--- |
| [Try the desktop app](docs/web/how-to/try-the-desktop-app.md) | Install, first map in five minutes, keyboard |
| [Harden your computer](docs/web/how-to/harden-your-computer.md) | Disk encryption, swap, what the app protects and what it cannot |
| [Encrypted format](docs/encrypted-format.md) · [Map format](docs/map-format.md) | The files, byte by byte |
| [Security assessment](docs/security-assessment.md) · [Decisions](docs/decisions/README.md) | Threat model, and why things are the way they are |
| [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) | What is next, what changed |

## Development

```sh
cargo test && cargo clippy --all-targets -- -D warnings   # library and CLI
cd app && cargo test                                        # desktop app
```

CI also runs property tests, a dependency audit, CodeQL, a reproducible-build check and the minimum Rust version. See [CONTRIBUTING.md](CONTRIBUTING.md); report security issues as the [security policy](SECURITY.md) says.

**Use of AI.** Since December 2026 the code, tests and documentation are written by an AI assistant (Claude), under the maintainer's direction. The maintainer decides what the project does and how it should look and behave, and checks the result; changes are merged once every CI check passes.

## License

[AGPL-3.0-or-later](LICENSE). The graph canvas is a separate MIT crate, [egui-rflow](https://github.com/onyks-os/egui-rflow).
