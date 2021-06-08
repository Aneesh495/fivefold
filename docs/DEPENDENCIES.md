# Dependency and Original-Work Inventory

This document tracks all external dependencies used by Fivefold, their pinned versions, purpose, scope limits, and licenses, alongside the original domain subsystems implemented in-house.

## External Rust Dependencies

| Crate | Version | Purpose | Scope Limit | License |
| --- | --- | --- | --- | --- |
| `serde` | 1.x | Serialization traits and derive macros | Data marshaling only | MIT OR Apache-2.0 |
| `serde_json` | 1.x | JSON parsing and canonical output | Wire and bundle JSON only | MIT OR Apache-2.0 |
| `thiserror` | 2.x | Typed error derivation | Error boilerplate only | MIT OR Apache-2.0 |
| `clap` | 4.x | CLI argument parsing | Command routing only | MIT OR Apache-2.0 |
| `sha2` | 0.10 | SHA-256 content addressing and manifests | Artifact and bundle hashing | MIT OR Apache-2.0 |
| `rand` | 0.8 | Seeded PRNG for fuzzing and self-play | Reproducible RNG only | MIT OR Apache-2.0 |
| `rayon` | 1.10 | Data-parallel arena and audit workers | Thread pool execution only | MIT OR Apache-2.0 |
| `tokio` | 1.x | Async runtime for HTTP server | Server I/O only | MIT |
| `axum` | 0.8 | HTTP/JSON REST API router | Local server endpoints only | MIT |
| `tower-http` | 0.6 | Static asset serving and CORS headers | HTTP middleware only | MIT |
| `tracing` | 0.1 | Structured diagnostics | Logging only | MIT |
| `tracing-subscriber` | 0.3 | Log formatting | CLI/server log sink | MIT |

## External Frontend Dependencies (`web/`)

| Package | Version | Purpose | Scope Limit | License |
| --- | --- | --- | --- | --- |
| `react` | 19.x | Declarative UI rendering | View layer only | MIT |
| `react-dom` | 19.x | Browser DOM mounting | View layer only | MIT |
| `vite` | 6.x | Frontend bundling and dev server | Build tooling only | MIT |
| `typescript` | 5.x | Static type checking for UI | Build tooling only | Apache-2.0 |

## Original Domain Subsystems (Written from Scratch)

1. **`fivefold-core`**: Board bitmasks, incremental 4-axis line windows, structured move masks, independent slow board oracle, RIF Renju forbidden-move recursion (overline, double-four, single-line double-four, recursive double-three, win precedence), Swap2 and Soosyrv-8 opening state machines, D4 symmetry proofs, Zobrist hashing, SGF/PSQ/JSON parser and strict validator.
2. **`fivefold-threat`**: Allis-style Threat-Space Search (gain, cost, rest squares, dependency graphs, conflicts, all-defenses reduction), VCF and VCT solvers, Proof-Number / df-pn search with DAG identity tracking and transposition handling, proof certificate exporter.
3. **`fivefold-eval`**: Handcrafted pattern/shape/tempo evaluation and original pure-Rust self-play neural policy/value trainer (AdamW/SGD, logged loss curves, three independent seeds, holdout checks).
4. **`fivefold-search`**: Limit-aware PVS/alpha-beta search with layered move ordering, killer/history tables, transposition table, small-board exact solver, and policy-guided ranking (without unsafe ML pruning).
5. **`fivefold-verify`**: Completely independent slow legality and child-derivation oracle verifying proof DAGs, exhaustive defense sets, opening transitions, and semantic negative controls.
6. **`fivefold-arena`**: Automated fixture auditor (500+ scenarios, 5,000+ frozen states), tactical proof runner (100+ cases), and 2,000+ game side-swapped arena harness.
7. **`fivefold-server` & `web/`**: Interactive web frontend and JSON API for Human vs Bot, Swap2 opening flow, practice mode, engine vs engine, threat/proof explorer, illegal-move explanations, and replay.
