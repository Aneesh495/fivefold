# ADR-0012: Deterministic Evidence Bundles, Reproducible Manifests, and Tag-Verified Releases

## Status
Accepted

## Context
Published releases often fail end users when build artifacts are missing runtime static assets (`web/dist`), when GitHub Release tags point to a different commit than tested builds, or when claimed benchmark/verification reports cannot be reproduced offline.

## Decision
Standardize a deterministic release & acceptance pipeline:
- `fivefold-cli acceptance` and `fivefold-cli verify --negative-controls` emit self-contained JSON reports plus `manifest.json` and `evidence_index.json` inside `artifacts/acceptance/`.
- `scripts/package_release.sh` stages `target/release/fivefold-cli`, built `web/dist/`, `README.md`, `Makefile`, and acceptance evidence JSONs into `dist/fivefold-<tag>-<os>-<arch>.tar.gz` paired with GNU-compatible `SHA256SUMS.txt` verified via `scripts/verify_release_sums.sh`.
- `.github/workflows/release.yml` builds and attaches signed archives directly from annotated git tags (`v*`) matching the tested `main` commit SHA.

## Consequences
- Any consumer can verify both tarball integrity (`shasum -a 256 -c`) and cryptographic/semantic proof verification (`fivefold-cli proof-verify`) from extracted assets alone.
