# Fivefold Asset Registry

All generated binaries, evidence artifacts, model checkpoints, datasets, and diagrams are inventoried below alongside regeneration commands and local size expectations under the 5 GB storage budget.

## Source & Documentation Assets (Versioned in Git)

| Asset Path | Purpose | Producer / Check Command |
| --- | --- | --- |
| `crates/*/src/*.rs`, `crates/*/tests/*.rs` | Eight-crate Rust workspace and test suite | `make test` |
| `web/src/**`, `web/package.json` | React + TypeScript interactive board workbench | `make web-build` |
| `fixtures/replays/*` | Validated `.psq` and `.ffrec.json` replay test corpus | `make replay` |
| `docs/adr/0001..0012-*.md` | Architecture Decision Records | Reviewed in git |
| `docs/diagrams/*.dot` | Editable Graphviz source diagrams | `make diagrams` |
| `docs/diagrams/rendered/*.svg` | Rendered SVG architecture and flow diagrams | `make diagrams` |
| `docs/walkthroughs/*.md` | Source-linked operational walkthroughs | Reviewed in git |
| `scripts/package_release.sh`, `scripts/verify_release_sums.sh` | Deterministic release archive builder and SHA-256 checker | `scripts/package_release.sh` |

## Generated Artifacts (Gitignored Runtime / Acceptance Outputs)

| Artifact Directory | Key Files | Producer Command |
| --- | --- | --- |
| `target/release/fivefold-cli` | Optimized single-binary CLI and web server | `make build` |
| `web/dist/` | Compiled SPA static bundle served by `fivefold-cli serve` | `make web-build` |
| `artifacts/demo/` | Integrated Swap2 + Renju foul/defense showcase JSON & SVG | `make demo` |
| `artifacts/proofs/` | 120+ standalone tactical `ProofCertificate` JSONs & manifest | `make prove-threat` |
| `artifacts/bench/` | PVS, df-pn, and hybrid search benchmark timings & NPS | `make bench` |
| `artifacts/replay/` | Replay validation report for `fixtures/replays` | `make replay` |
| `artifacts/acceptance/` | Full gate evidence (`audit_summary.json`, `proof_summary.json`, `arena_summary.json`, `training_report.json`, `verification_report.json`, `negative_controls_report.json`, `evidence_index.json`, `manifest.json`, trained weight checkpoints `seed_1..3.json`) | `make acceptance` |
| `artifacts/screenshots/` | Real Playwright browser desktop & mobile screenshots (`01..04.png`) | Live browser E2E runner |
| `dist/` | Redistributable release tarballs, `.SHA256SUMS.txt`, and `RELEASE_NOTES.md` | `scripts/package_release.sh` |

## Cleanup and Disk Hygiene

- Run `du -sh .` to verify total directory consumption stays comfortably under the 5 GB cap.
- Run `make clean` or remove `/target/` / `/artifacts/` to reclaim build intermediates; all acceptance and release artifacts regenerate deterministically from committed source code.
