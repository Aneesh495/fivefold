# Fivefold Verification and Empirical Results Summary

All quantitative measurements below are recorded directly from `artifacts/acceptance/`, `artifacts/bench/`, `artifacts/diagnostics/`, and live Playwright browser E2E runs.

## 1. Dual-Oracle Audit and Differential Verification

- **Scenario Fixtures (`audit_summary.json`)**: `520 / 520` passed (`0` failures) across freestyle, Swap2, RIF Renju, Soosyrv-8, and bounded small boards.
- **Frozen Game States (`audit_summary.json`)**: `5,200 / 5,200` checked identically against `SlowBoardOracle`.
- **Random Self-Play Fuzz (`audit_summary.json`)**: `132` fuzz games, `5,200` fuzz states verified without oracle mismatch.
- **CLI Differential Check (`differential-check --sequences 50 --plies 40`)**: `50` sequences, `1,983` states, `383` compact-FEN roundtrips, `0` mismatches.
- **Cross-Crate System Diagnostics (`diagnostics`)**: `D4` group axioms passed (`true`), RIF Renju edge cases `16 / 16`, tactical motif benchmarks `6 / 6`, adversarial record corruptions rejected `8 / 8`, multi-format replay corpus `4 / 4`.

## 2. Tactical Proof Generation and Independent Verification

- **Proof Bundle (`proof_summary.json`, `verification_report.json`)**: `120 / 120` nontrivial proof certificates (`40` VCF L-shape, `30` Renju foul defense traps, `50` VCT open-three forcing chains) generated and independently attested across `128` manifest files and `2` replays (`passed: true`, `failure_reasons: []`).
- **Semantic Negative Controls (`negative_controls_report.json`)**: `7 / 7` injected corruptions (with recomputed manifest SHA-256 hashes where applicable) **rejected cleanly** for their exact semantic defects:
  1. `nc1_altered_defense_set` -> `IncompleteDefenseCoverage`
  2. `nc2_false_terminal_claim` -> `FalseTerminal`
  3. `nc3_wrong_opening_profile` -> `ProfileOrOpeningMismatch`
  4. `nc4_broken_replay_transition` -> `broken_replay`
  5. `nc5_rollup_denominator_tamper` -> `arena_rollup_mismatch`
  6. `nc6_missing_manifest_artifact` -> `missing_artifact` / `corrupt_proof_certificate`
  7. `nc_guessed_value_claim` -> `GuessedOrUnprovedClaim`

## 3. Machine Learning Holdout & Three-Seed Evaluation

From `artifacts/acceptance/training_report.json` (`leakage_check_passed: true`, `36` train games / `373` train samples vs `9` frozen holdout games / `89` holdout samples, dataset SHA-256 `95072cb10ef3c35c5b535e9c0ac16da12ad4eb1415c6d4b41dc61e26a2e74270`):

| Model / Seed | Holdout Policy Top-1 | Holdout Policy Top-3 | Policy Cross-Entropy | Holdout Value MSE |
| --- | --- | --- | --- | --- |
| Classical Baseline | `39.3%` (`0.3933`) | N/A | N/A | `1.0606` |
| Seed `101` (Selected) | `58.4%` (`0.5843`) | `78.7%` (`0.7865`) | `1.2186` | `0.0845` |
| Seed `202` | `58.4%` (`0.5843`) | `82.0%` (`0.8202`) | `1.2971` | `0.1870` |
| Seed `303` | `61.8%` (`0.6180`) | `78.7%` (`0.7865`) | `1.3016` | `0.0505` |

## 4. Side-Swapped 2,000-Game Multi-Profile Arena

From `artifacts/acceptance/arena_summary.json` (`2,000 / 2,000` paired games completed, `0` illegal moves, `30` honest bounded-budget timeouts in Renju):

| Profile Slug | Games | Black / White / Draw | Learned W | Classical W | Timeouts | Avg Plies |
| --- | --- | --- | --- | --- | --- | --- |
| `freestyle` | 400 | `309 / 91 / 0` | 219 | 181 | 0 | 34.97 |
| `standard-swap2` | 400 | `162 / 136 / 102` | 112 | 186 | 0 | 48.63 |
| `renju-rif` | 400 | `42 / 271 / 87` | 159 | 154 | 17 | 51.78 |
| `renju-rif-soosyrv8` | 400 | `86 / 176 / 138` | 110 | 152 | 13 | 50.37 |
| `9x9-freestyle` | 400 | `111 / 27 / 262` | 73 | 65 | 0 | 55.43 |
| **Total** | **2,000** | **`710 / 701 / 589`** | **673** | **738** | **30** | **48.23** |

Learned policy priors improve win rate cleanly on `freestyle` (`219` vs `181`), `9x9-freestyle` (`73` vs `65`), and marginally on `renju-rif` (`159` vs `154`), while the deterministic classical evaluator holds an advantage on `standard-swap2` (`186` vs `112`) and `renju-rif-soosyrv8` (`152` vs `110`) where Swap/5th-move tactical precision dominates.

## 5. Search & Proof Frontier Benchmarks

From `artifacts/bench/bench_summary.json`:

| Profile | Budget / Mode | Classical Depth / Nodes / NPS | Learned Depth / Nodes / NPS | Proof Status |
| --- | --- | --- | --- | --- |
| `5x5-freestyle` | Exhaustive `df-pn` | N/A | N/A | `ProvedWin` (`50` nodes, `0` ms) |
| `freestyle` | Midgame `VCF` | N/A | N/A | `ProvedWin` (`5` nodes, `8` ms) |
| `standard-swap2` | Balanced opening root | N/A | N/A | `Unresolved (expected)` (`6` nodes) |
| `freestyle` | 100 ms PVS | Depth `4`, `2,304` nodes, `22.3k NPS` | Depth `4`, `2,304` nodes, `20.6k NPS` | Bounded |
| `freestyle` | 250 ms PVS | Depth `4`, `5,888` nodes, `22.6k NPS` | Depth `4`, `5,376` nodes, `21.1k NPS` | Bounded |
| `renju-rif` | 100 ms PVS | Depth `2`, `256` nodes, `436 NPS` | Depth `2`, `256` nodes, `473 NPS` | Bounded |
| `renju-rif` | 250 ms PVS | Depth `2`, `256` nodes, `444 NPS` | Depth `2`, `256` nodes, `470 NPS` | Bounded |

## 6. Live Browser E2E Verification (`web/tests/e2e.mjs`)

Verified against running `fivefold-cli serve` over real DOM, SVG, keyboard, and HTTP endpoints with zero 404s, zero page errors, and zero HTTP 5xx responses across desktop (`1440x900`) and mobile (`390x844`):
- `initial_load_zobrist_wdl`, `help_modal`, `human_vs_bot_and_keyboard_undo`
- `swap2_place_two_more_and_undo`
- `renju_foul_defense_proof_dag_svg`, `renju_illegal_3x3_foul_banner`
- `engine_vs_engine_cancel`, `rule_compare_and_quick_match_arena`
- `replay_valid_and_invalid_sgf_rejection`, `session_reload_recovery`, `mobile_390x844_no_overflow`
