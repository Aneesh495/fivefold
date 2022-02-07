# Walkthrough 04: Live Browser Workbench, API Sync, and Gomocup REPL

This walkthrough connects interactive React UI controls (`web/src/`), Axum server endpoints (`crates/fivefold-server/`), and stdin/stdout Gomocup tournament play (`crates/fivefold-cli/src/gomocup_repl.rs`).

![Server and Browser UI Loop](../diagrams/rendered/11-server-ui-state-loop.svg)

## 1. Starting the Server and Inspecting Capabilities

1. Build `web/dist`: `make web-build`.
2. Start the HTTP server:
   ```bash
   ./target/release/fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist
   ```
3. Query `/api/health` and `/api/profiles` ([routes.rs](../../crates/fivefold-server/src/routes.rs)) to confirm all eight rule profiles and opening catalogs (`builtin_rif_catalog`, `builtin_opening_atlas`) are active.

## 2. Authoritative Board, Search Cancellation, and Multi-PV

- **Session identity**: Every session exposes `state.board.zobrist_hash` rendered in `[data-testid="state-zobrist"]` in [App.tsx](../../web/src/App.tsx).
- **Bot moves & cancellation**: Clicking `Play Bot Move` or toggling `Auto` starts an async search task bounded by `time_limit_ms` (`POST /api/games/{id}/bot-move`). Pressing `Cancel Search` invokes `POST /api/games/{id}/cancel`, aborting long searches safely without corrupting `GameState`.
- **Multi-PV & Heatmaps**: [MultiPvExplorer.tsx](../../web/src/components/MultiPvExplorer.tsx) and [ThreatHeatmapPanel.tsx](../../web/src/components/ThreatHeatmapPanel.tsx) fetch top variations (`/api/games/{id}/multi-pv`) and stone threat intensity overlays (`/api/games/{id}/spatial-heatmap`).

## 3. Importing, Exporting, and Replay Verification

- **Replay & Import tab (`ReplayPanel.tsx`)**: Accepts `.ffrec.json` and `.psq` records or `ff1:...` compact FEN strings. Invalid SGF or malformed records surface structured HTTP error messages in the error banner (`[data-testid="banner-error"]`).
- **SGF Export (`SgfAnnotationPanel.tsx`)**: Exports full variation annotations via `GET /api/games/{id}/sgf-export` backed by [sgf_exporter.rs](../../crates/fivefold-core/src/sgf_exporter.rs).

## 4. External GUIs via Gomocup / Piskvork Wire Protocol

To connect external Piskvork-compatible GUIs or automated testers over stdin/stdout:
```bash
./target/release/fivefold-cli gomocup --profile freestyle
```
`run_gomocup_stdio_loop` ([gomocup_repl.rs](../../crates/fivefold-cli/src/gomocup_repl.rs)) handles `START`, `BEGIN`, `TURN`, `BOARD`, `SWAP2BOARD` (`DONE`-terminated blocks), `INFO timeout_turn`, `TAKEBACK`, `RESTART`, `ABOUT`, and `END`, validating every move against the same `GameState` and `Board` rules as the web UI.
