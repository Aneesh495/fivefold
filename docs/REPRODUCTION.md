# Fivefold Clean-Room Reproduction Guide

Follow these steps to reproduce the build, test suite, tactical proof bundle, 2,000-game arena, independent verification, and web workbench from a fresh clone.

## Prerequisites

- Rust toolchain (`rustc` / `cargo`, edition 2021)
- Node.js + npm (for building `web/dist`)
- Graphviz (`dot`, optional for regenerating `docs/diagrams/rendered/*.svg`)

## 1. Clone and Bootstrap

```bash
git clone https://github.com/Aneesh495/fivefold.git
cd fivefold
cd web && npm ci && cd ..
```

## 2. Build Binary, Frontend, and Diagrams

```bash
make build
make web-build
make diagrams
make doctor
```

On environments with a custom TLS CA file, export `CARGO_HTTP_CAINFO="$SSL_CERT_FILE"` before `cargo` commands.

## 3. Run Unit, Differential, and Integration Tests

```bash
make test
./target/release/fivefold-cli diagnostics --out artifacts/diagnostics
./target/release/fivefold-cli differential-check --sequences 50 --plies 40
```

## 4. Reproduce Proofs, Benchmarks, Replay, and Full Acceptance

```bash
make demo
make replay
make prove-threat
make proof-verify
make bench
make acceptance
make verify
```

Outputs are written under `artifacts/`:
- `artifacts/acceptance/audit_summary.json` (520 scenarios, 5,200 frozen states)
- `artifacts/acceptance/proof_summary.json` (120+ tactical proof certificates)
- `artifacts/acceptance/arena_summary.json` (2,000 paired side-swapped matches across core profiles)
- `artifacts/acceptance/training_report.json` (3-seed self-play ML training & holdout metrics)
- `artifacts/acceptance/verification_report.json` & `negative_controls_report.json` (independent verification + 6 semantic negative controls)
- `artifacts/acceptance/evidence_index.json` & `manifest.json` (SHA-256 attested artifact manifest)

## 5. Launch Interactive Web Workbench

```bash
./target/release/fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist
```

Open `http://127.0.0.1:8787` to play against bots, run Swap2/Soosyrv-8 openings, inspect RIF illegal move trees, explore VCF/VCT/df-pn proof graphs, and import/export `.ffrec.json`, `.psq`, or SGF records.

## 6. Package a Release Archive Locally

```bash
bash scripts/package_release.sh v0.1.0 macos-arm64
bash scripts/verify_release_sums.sh dist
```
