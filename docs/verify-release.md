# Verifying a whole release

[`scripts/verify-release.sh`](../scripts/verify-release.sh) checks everything a
release published, as a user would download it: every file against its Sigstore
signature and this repository's workflow at that tag, `SHA256SUMS`, and that
crates.io serves the signed crate. It needs `gh`, logged in, and
`pip install sigstore`.

```sh
scripts/verify-release.sh v0.1.0
```

The [`verify-release.yml`](../.github/workflows/verify-release.yml) workflow
runs it after every release and once a week. To check a single file, see
[verification.md](verification.md).
