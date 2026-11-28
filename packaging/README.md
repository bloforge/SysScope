# Packaging

Package manager manifests for sysscope. Each one points at the release zip.

| folder | manager | status |
| --- | --- | --- |
| `scoop/` | Scoop | template, needs the release hash |
| `winget/` | winget | template, needs the release hash |

## Release checklist

1. Run `scripts\check.ps1` on Windows, or `bash scripts/check.sh` elsewhere. Everything must pass.
2. Tag the release, for example `git tag -a v0.1.0 -m "sysscope 0.1.0"`, and push the tag. The release workflow builds the zip and opens a draft release.
3. Review the draft on GitHub, then publish it.
4. Copy the zip's hash from `SHA256SUMS.txt` into `scoop/sysscope.json` and `winget/bloforge.sysscope.installer.yaml`.
5. Submit the winget manifests to the winget repository. Scoop picks up the Scoop manifest from its bucket.

The manifest versions must match `Cargo.toml` and `CHANGELOG.md`.
