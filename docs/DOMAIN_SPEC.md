# Fivefold Domain Specification

This document specifies the mathematical and rule semantics enforced by `fivefold-core`, `fivefold-threat`, and `fivefold-verify`. Every board evaluation, replay import, and UI action must carry an explicit `RuleProfile`.

## Explicit Rule Profiles

| Slug | Board Size | Win Condition | Opening Protocol | Forbidden Moves | Exact Small Solver |
| --- | --- | --- | --- | --- | --- |
| `freestyle` | 15x15 | Five or more in a row | Direct play | None | Heuristic + Threat Proofs |
| `standard-swap2` | 15x15 | Exact five (6+ does not win) | RIF Swap2 | None | Heuristic + Threat Proofs |
| `renju-rif-2023` | 15x15 | Black exact five; White 5+ wins | Direct play | Black: overline, 4-4, recursive 3-3 | Heuristic + Renju Threat Proofs |
| `renju-rif-soosyrv8` | 15x15 | Black exact five; White 5+ wins | RIF Soosyrv-8 | Black: overline, 4-4, recursive 3-3 | Heuristic + Renju Threat Proofs |
| `5x5-freestyle` | 5x5 | Five or more in a row | Direct play | None | Exact Minimax / Proof |
| `7x7-freestyle` | 7x7 | Five or more in a row | Direct play | None | Exact Minimax / Proof |
| `9x9-freestyle` | 9x9 | Five or more in a row | Direct play | None | Bounded Exact Solver |
| `9x9-exact5` | 9x9 | Exact five | Direct play | None | Bounded Exact Solver |

See [ADR-0002](adr/0002-versioned-rule-profiles.md) for rule serialization and version immutability.

## RIF Renju Legality Precedence and Recursive Double-Three Verification

In Renju profiles, moves by White are never forbidden and any 5+ alignment wins immediately for White. For Black (`crates/fivefold-core/src/renju.rs`):

1. **Exact-Five Precedence**: If placing Black on an empty square completes an exact length-5 contiguous run in at least one of the 4 axes (horizontal, vertical, main diagonal, anti-diagonal), Black **wins immediately**, even if another axis simultaneously creates a double-four, double-three, or overline.
2. **Overline (`>= 6`)**: Without an exact five elsewhere, any contiguous run of 6 or more Black stones is illegal (forbidden foul).
3. **Double-Four (`4-4`)**: Creating two or more simultaneous fours (straight fours or broken fours that can extend to an exact five) by a single stone placement, even along two distinct segments of the same line, is forbidden.
4. **Recursive Double-Three (`3-3`)**: A candidate three (consecutive or jump three) only counts as a *true open three* if there exists at least one extension point completing a *true open four* (a four with two open ends, neither of which completes an overline) such that the extension point itself is a **legal** Black move under recursive foul checking. False double-threes where one branch relies on an illegal 4-4, overline, or nested 3-3 extension point are legal to play.

![Recursive RIF Renju Foul Evaluation](diagrams/rendered/04-renju-recursive-foul.svg)

## Opening Protocols: Swap2 and Soosyrv-8

Opening rules separate physical stone color (`Black` plays first on board, `White` second) from abstract match seats (`Seat::First`, `Seat::Second`) inside `GameState` (`crates/fivefold-core/src/opening.rs`):

### RIF Swap2 (`standard-swap2`)
- **Ply 1-3**: Seat 1 places opening stones 1 (Black), 2 (White), and 3 (Black).
- **Choice Phase**: Seat 2 chooses one of `StaySecond` (Seat 2 takes White), `SwapToBlack` (Seat 2 takes Black, next turn White), or `PlaceTwoMore` (places stone 4 White and stone 5 Black, passing final color choice back to Seat 1).
- **After Placement of Two More**: Seat 1 selects `TakeBlack` or `TakeWhite`. All state transitions push reversible undo frames preserving exact Zobrist root identity and phase tags.

![Swap2 State Machine](diagrams/rendered/02-swap2-state-machine.svg)

### RIF Soosyrv-8 (`renju-rif-soosyrv8`)
- Opens with one of the 26 named RIF openings (`renju_curriculum.rs` and `canonical_openings.rs`) or stones 1-3 followed by Seat 1 Swap choice, White stone 4, a symmetric set of up to 8 candidate 5th-move proposals validated for `D4` distinctness (`opening_validator.rs`), and Seat 2 selecting both its preferred fifth move and side.

![Soosyrv-8 State Machine](diagrams/rendered/03-soosyrv8-state-machine.svg)

## Threat Algebra and Proof Certificates

`fivefold-threat` distinguishes threats by category, gain square, cost squares, and dependency intervals (`threat.rs`, `threat_algebra.rs`):

- **Direct Threats**: Straight Five (terminal), Straight Four (unstoppable unless blocked cleanly / counter-five), Broken Four (1 defense square), Open Three (blockable at end or outer extensions), Broken Three, and Two-step threats (`VCT`).
- **Proof Search (`vcf.rs`, `vct.rs`, `pns.rs`, `dfpn.rs`)**: Solvers propagate proof and disproof numbers across AND/OR DAGs with cycle-aware transposition tables and explicit status discipline (`ProvedWin`, `ProvedLoss`, `ProvedDraw`, or `Unresolved`).

![Threat Gain, Cost, and Rest Squares](diagrams/rendered/05-threat-gain-cost-rest.svg)

![df-pn Threshold Propagation](diagrams/rendered/06-dfpn-threshold-propagation.svg)

## Serialization Formats

- **`.ffrec.json` (`FivefoldRecord`)**: Canonical schema containing `record_id`, `profile`, `opening_id`, `actions` (`Action`), expected terminal status, and metadata.
- **`.psq` (`psq.rs`)**: Classic Gomocup/Piskvork coordinate log parsed cleanly with explicit profile assignment.
- **Compact State (`compact_fen.rs`)**: `ff1:<profile>:<width>x<height>:<turn>:<phase>:<moves>` validated round-trip; rejects finished games when importing active search positions.
- **SGF (`sgf_exporter.rs`)**: Exports move trees, comments, and move coordinates for external Renju/Gomoku viewers.
