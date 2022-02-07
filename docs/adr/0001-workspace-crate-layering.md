# ADR-0001: Eight-Crate Workspace Decomposition and Dependency Acyclicity

## Status
Accepted

## Context
Gomoku and Renju tooling frequently entangles bitboard rule evaluation, heuristic search, proof verification, and HTTP/UI glue inside a single monolithic crate or executable. That coupling creates subtle risks: search optimizations (like pseudo-legal move generation or pruning shortcuts) can leak unverified assumptions into rule enforcement or proof validation.

## Decision
Partition the Rust implementation into eight strictly layered workspace crates (`fivefold-core`, `fivefold-threat`, `fivefold-eval`, `fivefold-search`, `fivefold-verify`, `fivefold-arena`, `fivefold-server`, and `fivefold-cli`) forming a directed acyclic graph:
- `fivefold-core` defines coordinates, bitmasks, profiles, RIF Renju recursion, Swap2/Soosyrv-8 state machines, `SlowBoardOracle`, and strict record codecs with zero search or ML dependencies.
- `fivefold-threat` implements threat extraction, VCF, VCT, and df-pn/PNS proof search emitting `ProofCertificate`s.
- `fivefold-verify` depends only on `fivefold-core` and `fivefold-threat`, isolating independent proof checking from heuristic search and ML crates (`fivefold-eval`, `fivefold-search`).
- `fivefold-arena` and `fivefold-server`/`fivefold-cli` orchestrate benchmarks, acceptance bundles, Gomocup I/O, and the web workbench.

## Consequences
- `fivefold-verify` can be audited and compiled independently of search heuristics or ML weights.
- Any attempt to pass an unverified search score as a proof is structurally blocked by type and crate boundaries.
- Cross-crate refactors require updating explicit re-exports in each crate's `lib.rs`.
