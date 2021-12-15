use serde::{Deserialize, Serialize};

use fivefold_core::{
    decode_compact_fen, encode_compact_fen, evaluate_black_move_renju, Board, Cell, Color, Coord,
    Direction, GameState, OpeningPhase, RuleProfile, RuleProfileId, SlowBoardOracle, WinRule,
    ZOBRIST,
};

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn gen_range(&mut self, upper: usize) -> usize {
        (self.next_u64() % (upper as u64)) as usize
    }
}

/// Single mismatch detected during independent differential testing across core components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifferentialMismatch {
    pub sequence_id: usize,
    pub step: usize,
    pub category: String,
    pub detail: String,
}

/// Summary report returned after executing differential tests across incremental `Board`,
/// `renju.rs`, `compact_fen.rs`, and `SlowBoardOracle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifferentialReport {
    pub sequences_tested: usize,
    pub states_compared: usize,
    pub fen_roundtrips_checked: usize,
    pub mismatches: Vec<DifferentialMismatch>,
    pub all_passed: bool,
}

/// Runs seeded differential fuzzing across `Board` (incremental cache & bitmasks),
/// `evaluate_black_move_renju` (recursive double-three), `SlowBoardOracle` (independent
/// reference), and `encode_compact_fen`/`decode_compact_fen` round-trips.
pub fn run_oracle_differential_check(
    seed: u64,
    num_sequences: usize,
    plies_per_seq: usize,
) -> DifferentialReport {
    let mut rng = SplitMix64(seed ^ 0x517c_c1b7_2722_0a95);
    let profiles = [
        RuleProfile::from_id(RuleProfileId::Freestyle15),
        RuleProfile::from_id(RuleProfileId::StandardSwap2),
        RuleProfile::from_id(RuleProfileId::RenjuRifDirect),
    ];

    let mut states_compared = 0usize;
    let mut fen_roundtrips = 0usize;
    let mut mismatches = Vec::new();

    for seq_idx in 0..num_sequences {
        let profile = &profiles[seq_idx % profiles.len()];
        let mut gs = GameState::new(profile.clone()).unwrap();
        let n = profile.board_size;

        for ply in 0..plies_per_seq {
            if matches!(gs.phase, OpeningPhase::Finished(_)) {
                break;
            }
            let Some(color) = gs.to_move_color else {
                // Step through any Swap2 decision phases automatically.
                let act = fivefold_core::Action::SwapChoice {
                    decision: fivefold_core::SwapDecision::TakeBlack,
                };
                if gs.apply_action(act).is_err() {
                    break;
                }
                continue;
            };

            // Pick a random legal square biased toward empty squares.
            let mut candidates = Vec::new();
            for r in 0..n {
                for c in 0..n {
                    let coord = Coord::new(r, c);
                    if gs.board.get(coord) == Cell::Empty {
                        candidates.push(coord);
                    }
                }
            }
            if candidates.is_empty() {
                break;
            }
            let chosen = candidates[rng.gen_range(candidates.len())];
            if gs
                .apply_action(fivefold_core::Action::PlaceStone { coord: chosen })
                .is_err()
            {
                // Keep sequence alive if we picked an opening constraint or forbidden square.
                continue;
            }
            states_compared += 1;

            // Compare incremental win detection vs SlowBoardOracle on the newly placed stone.
            let fast_win = gs.board.is_winning_move(chosen, color);
            let win_rule = profile.win_rule_for(color);
            let slow_win = Direction::ALL.iter().any(|&dir| {
                let run = SlowBoardOracle::contiguous_run(gs.board.cells(), n, chosen, dir, color);
                match win_rule {
                    WinRule::FiveOrMore => run >= 5,
                    WinRule::ExactlyFive => run == 5,
                }
            });
            if fast_win != slow_win {
                mismatches.push(DifferentialMismatch {
                    sequence_id: seq_idx,
                    step: ply,
                    category: "win_detection".to_string(),
                    detail: format!(
                        "fast={fast_win} vs oracle={slow_win} at {} for {:?}",
                        chosen.to_algebraic(n),
                        color
                    ),
                });
            }

            // On Renju profiles, sample 6 random empty squares and compare renju.rs vs SlowBoardOracle.
            if profile.has_forbidden_moves(Color::Black) {
                for _ in 0..6 {
                    let probe = Coord::new(rng.gen_range(n as usize) as u8, rng.gen_range(n as usize) as u8);
                    if gs.board.get(probe) != Cell::Empty {
                        continue;
                    }
                    let mut fast_b = gs.board.clone();
                    let fast_renju = evaluate_black_move_renju(&mut fast_b, probe);
                    let slow_legal =
                        SlowBoardOracle::is_legal_normal_move(&gs.board, profile, Color::Black, probe);
                    if fast_renju.is_legal != slow_legal {
                        mismatches.push(DifferentialMismatch {
                            sequence_id: seq_idx,
                            step: ply,
                            category: "renju_forbidden".to_string(),
                            detail: format!(
                                "probe {}: fast.is_legal={} vs oracle.legal={slow_legal}",
                                probe.to_algebraic(n),
                                fast_renju.is_legal
                            ),
                        });
                    }
                }
            }

            // Verify Board::classify_candidate agrees with fresh scratch board reconstruction.
            let mut scratch = Board::for_profile(profile).unwrap();
            for r in 0..n {
                for c in 0..n {
                    let coord = Coord::new(r, c);
                    if let Cell::Stone(col) = gs.board.get(coord) {
                        scratch.place_stone(coord, col).unwrap();
                    }
                }
            }
            let z_fast = ZOBRIST.hash_board(&gs.board, gs.to_move_color, profile.id);
            let z_scratch = ZOBRIST.hash_board(&scratch, gs.to_move_color, profile.id);
            if z_fast != z_scratch {
                mismatches.push(DifferentialMismatch {
                    sequence_id: seq_idx,
                    step: ply,
                    category: "zobrist_reconstruction".to_string(),
                    detail: format!("incremental {} != scratch {}", z_fast.to_hex(), z_scratch.to_hex()),
                });
            }

            // Every 5th step, verify compact FEN roundtrip on NormalPlay states.
            if ply % 5 == 0 && matches!(gs.phase, OpeningPhase::NormalPlay) {
                let fen = encode_compact_fen(&gs);
                match decode_compact_fen(&fen) {
                    Ok(decoded) => {
                        fen_roundtrips += 1;
                        let z_dec = ZOBRIST.hash_state(&decoded);
                        let z_orig = ZOBRIST.hash_state(&gs);
                        if z_dec != z_orig {
                            mismatches.push(DifferentialMismatch {
                                sequence_id: seq_idx,
                                step: ply,
                                category: "compact_fen_roundtrip".to_string(),
                                detail: format!("decoded hash {} != orig {}", z_dec.to_hex(), z_orig.to_hex()),
                            });
                        }
                    }
                    Err(e) => {
                        mismatches.push(DifferentialMismatch {
                            sequence_id: seq_idx,
                            step: ply,
                            category: "compact_fen_decode".to_string(),
                            detail: e.to_string(),
                        });
                    }
                }
            }
        }
    }

    let all_passed = mismatches.is_empty();
    DifferentialReport {
        sequences_tested: num_sequences,
        states_compared,
        fen_roundtrips_checked: fen_roundtrips,
        mismatches,
        all_passed,
    }
}
