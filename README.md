# Fivefold

Fivefold is a Gomoku and Renju tactical analysis engine, threat-space proof generator and independent verifier, self-play policy-value evaluator, Gomocup/Piskvork wire-protocol engine, and interactive web workbench with explicit versioned rule profiles.

## Supported Rule Profiles

- **Freestyle (`freestyle`)**: 15x15 board where any contiguous line of five or more stones wins.
- **Standard + Swap2 (`standard-swap2`)**: 15x15 exactly-five win condition (overlines of 6+ do not win) paired with the full RIF Swap2 opening protocol.
- **RIF Renju Direct (`renju-rif`)**: 15x15 asymmetric Renju rules with Black overline, double-four (`4-4`), and recursively verified double-three (`3-3`) prohibitions, exact-five win precedence, and White overline wins.
- **RIF Renju Soosyrv-8 (`renju-rif-soosyrv8`)**: Official RIF Soosyrv-8 opening sequence (stones 1-3, Swap choice, white 4th move, D4-distinct 5th-move proposals, second swap decision).
- **Bounded Exact Small Boards (`5x5-freestyle`, `7x7-freestyle`, `9x9-freestyle`, `9x9-exact5`)**: Exact endgame and proof targets.

## Local browser rules lab

The browser-only build in `web/browser` uses the original Rust rules core compiled to WebAssembly. It supports local two-seat game actions, rule profiles, native opening choices and undo, per-square legality explanations, tactical candidate priorities, and spatial analysis. It does not claim to include the full desktop search/model/proof or server sessions. No data leaves the browser.

Run `cargo test --locked --manifest-path web/browser/Cargo.toml` to test the adapter, then `sh web/browser/build.sh` with the wasm32 target and wasm-bindgen CLI 0.2.105 installed. Serve `web/browser/dist` locally. Production browser checks are separate from the native workspace suite.

## Quick Start

```bash
# Build optimized binary and frontend SPA bundle
make build
make web-build

# Check runtime health and profiles
./target/release/fivefold-cli doctor

# Run the live interactive browser workbench at http://127.0.0.1:8787
./target/release/fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist

# Or connect a Piskvork / Gomocup GUI over stdio
./target/release/fivefold-cli gomocup --profile freestyle
```

## Verification & Acceptance Targets

```bash
make test         # Full Rust workspace unit & integration suites
make demo         # Integrated Swap2 + Renju forbidden check + VCF defense demo
make replay       # Validate built-in and fixtures/replays records
make prove-threat # Generate 120 tactical proof certificates
make proof-verify # Independently verify proof bundle + negative controls
make bench        # Search & df-pn proof frontier benchmarks
make acceptance   # 520 scenarios, 5,200 frozen states, 3-seed ML, 120 proofs, 2,000 paired games
make verify       # Independent oracle bundle verification & 7 semantic negative controls
make diagrams     # Render docs/diagrams/*.dot to docs/diagrams/rendered/*.svg
```

Live browser end-to-end verification (Playwright + Chromium):
```bash
./target/release/fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist &
node web/tests/e2e.mjs
```

## Architecture & Documentation

- [System Architecture](docs/ARCHITECTURE.md)
- [Domain Specification](docs/DOMAIN_SPEC.md)
- [Empirical Results Summary](docs/RESULTS_SUMMARY.md)
- [Experiment & Verification Plan](docs/EXPERIMENT_PLAN.md)
- [Asset Registry](docs/ASSET_REGISTRY.md)
- [Failure & Recovery Runbook](docs/FAILURE_RUNBOOK.md)
- [Clean-Room Reproduction Guide](docs/REPRODUCTION.md)
- [Build Status](docs/BUILD_STATUS.md)
- [Architecture Decision Records (`docs/adr/`)](docs/adr/)
- [Diagrams (`docs/diagrams/`)](docs/diagrams/)
- [Source-Linked Walkthroughs (`docs/walkthroughs/`)](docs/walkthroughs/)
