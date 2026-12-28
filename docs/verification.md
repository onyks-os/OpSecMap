# Verifying a download

Every file of a [release](https://github.com/onyks-os/OpSecMap/releases) has a
Sigstore signature beside it, `<file>.sigstore.json`. It proves that the file
was built by this repository's workflow from the tagged source. There is no key
to download or trust.

Download the file and its `.sigstore.json` into one folder, then, for the
desktop app:

```sh
pip install sigstore
sigstore verify identity opsecmap-app-0.1.0.flatpak \
  --cert-oidc-issuer https://token.actions.githubusercontent.com \
  --cert-identity https://github.com/onyks-os/OpSecMap/.github/workflows/package-flatpak-app.yml@refs/tags/v0.1.0
```

It prints `OK` and the file name. For another file, change its name and the
workflow in `--cert-identity`:

| File | Workflow |
| :--- | :--- |
| `opsecmap-app-<version>.flatpak` | `package-flatpak-app.yml` |
| `opsecmap-<version>.flatpak` | `package-flatpak.yml` |
| `.deb` | `package-deb.yml` |
| `.rpm` | `package-rpm.yml` |
| `.pkg.tar.zst` | `package-arch.yml` |
| `opsecmap`, `.crate`, `SHA256SUMS` | `release.yml` |

An SBOM, `<file>.cdx.json`, is signed by the same workflow as its file.
`SHA256SUMS` covers only the files of `release.yml`.

To check a whole release at once, see [verify-release.md](verify-release.md).
