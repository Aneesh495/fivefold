# ADR-0011: Dual Protocol Delivery (Axum HTTP/SPA Workbench + Gomocup Stdio Loop)

## Status
Accepted

## Context
Users need an interactive browser workbench supporting keyboard, mouse, and touch across desktop and mobile viewports (Human vs Bot, Swap2, Practice, Replay, Rule Compare, Swiss Arena, Proof Explorer), while tournament managers (Piskvork/Gomocup) interact over a standard line-oriented stdin/stdout protocol.

## Decision
Deliver both interfaces atop the shared domain crates:
- `fivefold-server` (`crates/fivefold-server/src/routes.rs`) serves a REST JSON API plus the embedded React/TypeScript SPA (`web/dist`), including `AbortController` search cancellation, session persistence, `ReplayResponse` validation, and visual `ProofGraphSvg` rendering.
- `fivefold-cli gomocup` (`crates/fivefold-cli/src/gomocup_repl.rs`) plus `gomocup_protocol.rs` implements `START`, `RESTART`, `BEGIN`, `TURN`, `BOARD`, `SWAP2BOARD`, `TAKEBACK`, `INFO`, `ABOUT`, and `END`.

## Consequences
- All rule legality, Swap2 phases, and Zobrist invariants remain identical across UI, REST API, CLI batch jobs, and Gomocup matches.
