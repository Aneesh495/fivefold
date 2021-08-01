use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule};

pub const MOVE_FEATURE_DIM: usize = 16;
pub const BOARD_FEATURE_DIM: usize = 24;

/// Extracts a normalized 16-dimensional tactical & positional feature vector for candidate `coord`
/// when `to_move` is considering playing there.
pub fn extract_move_features(
    board: &Board,
    profile: &RuleProfile,
    to_move: Color,
    coord: Coord,
) -> [f32; MOVE_FEATURE_DIM] {
    let n = board.size();
    let opp = to_move.opponent();
    let own = board.cell_summary(coord, to_move);
    let def = board.cell_summary(coord, opp);
    let own_rule = profile.win_rule_for(to_move);
    let opp_rule = profile.win_rule_for(opp);

    let own_win = if own.fives > 0 || (own_rule == WinRule::FiveOrMore && own.overlines > 0) {
        1.0
    } else {
        0.0
    };
    let opp_win = if def.fives > 0 || (opp_rule == WinRule::FiveOrMore && def.overlines > 0) {
        1.0
    } else {
        0.0
    };

    let mut r1_own = 0.0f32;
    let mut r1_opp = 0.0f32;
    let mut r2_total = 0.0f32;
    for dr in -2i16..=2i16 {
        for dc in -2i16..=2i16 {
            if dr == 0 && dc == 0 {
                continue;
            }
            if let Ok(nb) = Coord::checked(i16::from(coord.row) + dr, i16::from(coord.col) + dc, n) {
                match board.get(nb) {
                    Cell::Stone(c) => {
                        r2_total += 1.0;
                        if dr.abs() <= 1 && dc.abs() <= 1 {
                            if c == to_move {
                                r1_own += 1.0;
                            } else {
                                r1_opp += 1.0;
                            }
                        }
                    }
                    Cell::Empty => {}
                }
            }
        }
    }

    let center = Coord::new(n / 2, n / 2);
    let max_dist = (n as f32 / 2.0).max(1.0);
    let norm_center = 1.0 - (f32::from(coord.chebyshev_dist(center)) / max_dist).min(1.0);

    [
        own_win,
        (own.open_fours as f32).min(2.0) / 2.0,
        (own.closed_fours as f32).min(3.0) / 3.0,
        (own.open_threes as f32).min(3.0) / 3.0,
        (own.closed_threes as f32).min(3.0) / 3.0,
        (own.open_twos as f32).min(4.0) / 4.0,
        opp_win,
        (def.open_fours as f32).min(2.0) / 2.0,
        (def.closed_fours as f32).min(3.0) / 3.0,
        (def.open_threes as f32).min(3.0) / 3.0,
        (def.open_twos as f32).min(4.0) / 4.0,
        (r1_own / 8.0).min(1.0),
        (r1_opp / 8.0).min(1.0),
        (r2_total / 24.0).min(1.0),
        norm_center,
        if profile.has_forbidden_moves(to_move) && to_move == Color::Black {
            1.0
        } else {
            0.0
        },
    ]
}

/// Extracts a normalized 24-dimensional global board feature vector for the value head.
pub fn extract_board_features(
    board: &Board,
    profile: &RuleProfile,
    to_move: Color,
) -> [f32; BOARD_FEATURE_DIM] {
    let n = board.size();
    let total_cells = (usize::from(n) * usize::from(n)) as f32;
    let opp = to_move.opponent();

    let mut own_stones = 0.0f32;
    let mut opp_stones = 0.0f32;
    let mut own_fives = 0.0f32;
    let mut own_open4 = 0.0f32;
    let mut own_closed4 = 0.0f32;
    let mut own_open3 = 0.0f32;
    let mut own_closed3 = 0.0f32;
    let mut own_open2 = 0.0f32;
    let mut opp_fives = 0.0f32;
    let mut opp_open4 = 0.0f32;
    let mut opp_closed4 = 0.0f32;
    let mut opp_open3 = 0.0f32;
    let mut opp_closed3 = 0.0f32;
    let mut opp_open2 = 0.0f32;
    let mut own_center_mass = 0.0f32;
    let mut opp_center_mass = 0.0f32;
    let center = Coord::new(n / 2, n / 2);

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            match board.get(coord) {
                Cell::Stone(col) => {
                    let w = 1.0 - (f32::from(coord.chebyshev_dist(center)) / (f32::from(n) / 2.0)).min(1.0);
                    if col == to_move {
                        own_stones += 1.0;
                        own_center_mass += w;
                    } else {
                        opp_stones += 1.0;
                        opp_center_mass += w;
                    }
                }
                Cell::Empty => {
                    let s1 = board.cell_summary(coord, to_move);
                    if s1.fives > 0 {
                        own_fives += 1.0;
                    }
                    own_open4 += f32::from(s1.open_fours);
                    own_closed4 += f32::from(s1.closed_fours);
                    own_open3 += f32::from(s1.open_threes);
                    own_closed3 += f32::from(s1.closed_threes);
                    own_open2 += f32::from(s1.open_twos);

                    let s2 = board.cell_summary(coord, opp);
                    if s2.fives > 0 {
                        opp_fives += 1.0;
                    }
                    opp_open4 += f32::from(s2.open_fours);
                    opp_closed4 += f32::from(s2.closed_fours);
                    opp_open3 += f32::from(s2.open_threes);
                    opp_closed3 += f32::from(s2.closed_threes);
                    opp_open2 += f32::from(s2.open_twos);
                }
            }
        }
    }

    [
        own_stones / total_cells,
        opp_stones / total_cells,
        (own_stones - opp_stones) / 4.0,
        (own_fives / 4.0).min(1.0),
        (own_open4 / 4.0).min(1.0),
        (own_closed4 / 6.0).min(1.0),
        (own_open3 / 6.0).min(1.0),
        (own_closed3 / 10.0).min(1.0),
        (own_open2 / 14.0).min(1.0),
        (opp_fives / 4.0).min(1.0),
        (opp_open4 / 4.0).min(1.0),
        (opp_closed4 / 6.0).min(1.0),
        (opp_open3 / 6.0).min(1.0),
        (opp_closed3 / 10.0).min(1.0),
        (opp_open2 / 14.0).min(1.0),
        (own_center_mass / 12.0).min(1.0),
        (opp_center_mass / 12.0).min(1.0),
        if to_move == Color::Black { 1.0 } else { 0.0 },
        if profile.symmetric_rules { 1.0 } else { 0.0 },
        if profile.has_forbidden_moves(to_move) && to_move == Color::Black {
            1.0
        } else {
            0.0
        },
        if profile.win_rule_for(to_move) == WinRule::ExactlyFive {
            1.0
        } else {
            0.0
        },
        f32::from(n) / 19.0,
        ((own_open3 + own_closed4) - (opp_open3 + opp_closed4)).clamp(-6.0, 6.0) / 6.0,
        1.0,
    ]
}
