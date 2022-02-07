# Fivefold System Architecture

Fivefold separates board legality, threat proof search, evaluation/ML, general search, independent verification, tournament evaluation, and the HTTP/SPA workbench across an eight-crate Rust workspace paired with a React TypeScript frontend.

![Workspace Crate Architecture](diagrams/rendered/01-crate-architecture.svg)

Source diagram: [01-crate-architecture.dot](diagrams/01-crate-architecture.dot)

## Workspace Layering and Dependency Direction

The crate dependency graph is strictly acyclic ([ADR-0001](adr/0001-workspace-crate-layering.md)):

| Crate | Primary Responsibility | Key Modules | Dependencies |
| --- | --- | --- | --- |
| `fivefold-core` | Coordinates, rule profiles, bitmasks, slow oracle, recursive RIF Renju rules, Swap2/Soosyrv-8 FSM, codecs | `board.rs`, `oracle.rs`, `renju.rs`, `opening.rs`, `profile.rs`, `psq.rs`, `record.rs`, `compact_fen.rs`, `sgf_exporter.rs` | std, serde, sha2 |
| `fivefold-threat` | Threat algebra, gain/cost/rest squares, VCF, VCT, PNS, df-pn with DAG tracking, proof certificates | `threat.rs`, `threat_algebra.rs`, `vcf.rs`, `vct.rs`, `pns.rs`, `dfpn.rs`, `certificate.rs`, `proof_serializer.rs` | `fivefold-core` |
| `fivefold-eval` | Classical tactical weights, feature extraction, `PolicyValueNet`, TD(lambda), Brier calibration, checkpoints | `classical.rs`, `features.rs`, `model.rs`, `trainer.rs`, `calibration.rs`, `td_learner.rs`, `checkpoint_store.rs` | `fivefold-core`, `fivefold-threat` |
| `fivefold-search` | Limit-aware PVS/alpha-beta, transposition tables, quiescence, PUCT, endgame DB, bounded small-board solver | `alphabeta.rs`, `engine.rs`, `transposition_table.rs`, `quiescence.rs`, `small_solver.rs`, `mcts_pu.rs`, `multi_pv.rs` | `fivefold-core`, `fivefold-threat`, `fivefold-eval` |
| `fivefold-verify` | Independent slow-oracle proof checker, replay auditor, manifest signer, 6 semantic negative controls | `proof_checker.rs`, `bundle_verifier.rs`, `negative_controls.rs`, `replay_auditor.rs`, `oracle_differential.rs` | `fivefold-core`, `fivefold-threat` |
| `fivefold-arena` | 520+ scenarios, 5,200+ frozen states, 120+ proof runner, 2,000+ paired arena matches, Swiss, Elo | `audit.rs`, `proof_suite.rs`, `arena.rs`, `acceptance.rs`, `benchmarks.rs`, `elo_estimator.rs`, `swiss_tournament.rs` | `fivefold-core`, `fivefold-threat`, `fivefold-eval`, `fivefold-search`, `fivefold-verify` |
| `fivefold-server` | Axum HTTP API, SSE streaming, session store, SGF/CSV export, RIF catalog/curriculum, static SPA serving | `routes.rs`, `sessions.rs`, `session_store.rs`, `dto.rs`, `heatmap_api.rs`, `live_match_runner.rs` | `fivefold-core`, `fivefold-threat`, `fivefold-eval`, `fivefold-search`, `fivefold-verify`, `fivefold-arena` |
| `fivefold-cli` | Unified CLI entry point (`doctor`, `demo`, `prove-threat`, `arena`, `acceptance`, `verify`, `gomocup`, `serve`) | `main.rs`, `diagnostics_export.rs`, `gomocup_repl.rs` | Workspace crates |

## Verification Isolation Boundary

`fivefold-verify` imports **only** `fivefold-core` and `fivefold-threat` (plus standard serialization and hashing crates). It does not link `fivefold-eval` or `fivefold-search`, ensuring that tactical proof acceptance never shares code paths with heuristic search pruning or learned evaluation weights ([ADR-0009](adr/0009-independent-verifier-negative-controls.md)).

![Independent Oracle Verification](diagrams/rendered/08-independent-oracle-verification.svg)

## Execution Loops

1. **Legality and Opening FSM**: `Board` maintains per-color bitmasks and a radius-6 active candidate cache alongside `SlowBoardOracle` for differential checks ([ADR-0003](adr/0003-dual-board-oracle-architecture.md)). Opening protocols wrap `Board` inside `GameState` with exact color-agnostic `Action` transitions and lossless `undo()` ([ADR-0005](adr/0005-seat-decoupled-opening-fsm.md)).
2. **Tactical Proof Engine**: Extracts per-player threats and legal defense sets (`vcf.rs`, `vct.rs`, `dfpn.rs`) and emits a content-addressed `ProofCertificate` storing status (`ProvedWin`, `ProvedLoss`, `ProvedDraw`, or `Unresolved`), nodes explored, and DAG edges ([ADR-0007](adr/0007-proof-certificates-unresolved-honesty.md)).
3. **Hybrid Bounded Search**: Probes the two-tier transposition table and VCF shortcut first, orders radius-6 candidates with TT moves, tactical shapes, killers, and optional policy priors, runs PVS with tactical quiescence, and respects wall-clock deadlines cleanly ([ADR-0010](adr/0010-ml-scope-containment.md)).
4. **Dual-Protocol Interface**: `fivefold-server` keeps authoritative game sessions and SSE streams synchronized with the browser SPA (`web/src/App.tsx`), while `fivefold-cli gomocup` exposes standard Piskvork/Gomocup protocol commands ([ADR-0011](adr/0011-dual-protocol-server-and-gomocup.md)).

## Architecture Decision Records and Diagrams

- All architectural decisions live in [docs/adr/](adr/) (`0001` through `0012`).
- All 12 editable Graphviz sources live in [docs/diagrams/](diagrams/) with SVG renders in [docs/diagrams/rendered/](diagrams/rendered/).
- Step-by-step code walkthroughs live in [docs/walkthroughs/](walkthroughs/).
