# Fivefold

Fivefold is a Gomoku and Renju tactical analysis, threat-space proof engine, and interactive web board supporting explicit rule profiles:

- **Freestyle (`freestyle`)**: Unrestricted 15x15 (or bounded small boards) where any contiguous line of five or more stones wins.
- **Standard + Swap2 (`standard-swap2`)**: 15x15 exactly-five win condition (overlines of 6+ do not win) with the full RIF Swap2 opening protocol.
- **RIF Renju (`renju-rif-2023`, `renju-rif-soosyrv8`)**: 15x15 asymmetric Renju rules with Black overline, double-four, and recursively verified double-three prohibitions, five-in-a-row win precedence, and White overline wins.
- **Bounded Small Profiles (`5x5-freestyle`, `7x7-freestyle`, `9x9-freestyle`, `9x9-exact5`)**: Exact exhaustive solver targets.

## Repository Layout

- `crates/fivefold-core`: Profiles, incremental line windows, slow board oracle, RIF Renju legality, Swap2/Soosyrv-8 opening state machine, symmetry proofs, Zobrist hashing, and record parsing.
- `crates/fivefold-threat`: Allis-style Threat-Space Search, VCF/VCT solvers, df-pn proof-number search with DAG tracking, and proof certificate export.
- `crates/fivefold-eval`: Handcrafted tactical/shape evaluator and self-play policy/value trainer.
- `crates/fivefold-search`: Limit-aware PVS/alpha-beta search with layered move ordering and small-board exact solver.
- `crates/fivefold-verify`: Independent slow-oracle defense coverage and proof DAG verifier.
- `crates/fivefold-arena`: Scenario auditor, frozen-state verifier, tactical proof runner, and side-swapped match arena.
- `crates/fivefold-server` & `web/`: Local HTTP API and responsive board frontend.
- `crates/fivefold-cli`: Unified command-line interface.

## Build and Verification Targets

See [Makefile](Makefile) and [docs/BUILD_STATUS.md](docs/BUILD_STATUS.md) for current entry points and verification status.
