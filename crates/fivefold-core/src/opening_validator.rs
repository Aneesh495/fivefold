use std::collections::HashSet;
use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::canonical_openings::{classify_rif_three_stone_opening, rif_26_openings, RifOpeningEntry};
use crate::coord::{Cell, Color, Coord, Symmetry};
use crate::error::CoreError;
use crate::profile::{OpeningProtocol, RuleProfile, WinRule};

/// Audit report describing symmetry stabilizers and tournament opening compliance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningAuditReport {
    pub profile_slug: String,
    pub protocol: OpeningProtocol,
    pub stone_count: u16,
    pub canonical_signature: String,
    pub stabilizer_order: usize,
    pub orbit_size: usize,
    pub matched_rif_opening: Option<String>,
    pub compliant: bool,
    pub notes: Vec<String>,
}

/// Computes the D4 stabilizer order (how many of the 8 board symmetries leave `board` unchanged)
/// and returns `(stabilizer_order, orbit_size, canonical_signature)`.
pub fn d4_symmetry_profile(board: &Board) -> (usize, usize, String) {
    let n = board.size();
    let mut stones: Vec<(Coord, Color)> = Vec::with_capacity(board.stone_count() as usize);
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Some(color) = board.get(coord).color() {
                stones.push((coord, color));
            }
        }
    }
    let canonical_sig = canonical_stones_signature(&stones, n);
    let mut stabilizer_order = 0usize;
    let mut distinct_sigs = HashSet::new();
    for sym in Symmetry::ALL {
        let mut transformed: Vec<(Coord, Color)> = stones
            .iter()
            .map(|&(coord, color)| (sym.apply(coord, n), color))
            .collect();
        transformed.sort_by_key(|&(c, color)| (c.row, c.col, color as u8));
        let sig = format_stone_sig(&transformed, n);
        if sig == format_sorted_base(&stones, n) {
            stabilizer_order += 1;
        }
        distinct_sigs.insert(sig);
    }
    (stabilizer_order.max(1), distinct_sigs.len(), canonical_sig)
}

fn format_sorted_base(stones: &[(Coord, Color)], n: u8) -> String {
    let mut sorted = stones.to_vec();
    sorted.sort_by_key(|&(c, color)| (c.row, c.col, color as u8));
    format_stone_sig(&sorted, n)
}

fn format_stone_sig(stones: &[(Coord, Color)], n: u8) -> String {
    let mut parts = Vec::with_capacity(stones.len());
    for &(c, color) in stones {
        let tag = if color == Color::Black { 'B' } else { 'W' };
        parts.push(format!("{tag}:{}", c.to_algebraic(n)));
    }
    parts.join(",")
}

/// Computes the lexicographically smallest D4-canonical signature string for `(Coord, Color)` pairs.
pub fn canonical_stones_signature(stones: &[(Coord, Color)], board_size: u8) -> String {
    let mut best: Option<String> = None;
    for sym in Symmetry::ALL {
        let mut transformed: Vec<(Coord, Color)> = stones
            .iter()
            .map(|&(coord, color)| (sym.apply(coord, board_size), color))
            .collect();
        transformed.sort_by_key(|&(c, color)| (c.row, c.col, color as u8));
        let sig = format_stone_sig(&transformed, board_size);
        if best.as_ref().map_or(true, |b| sig < *b) {
            best = Some(sig);
        }
    }
    best.unwrap_or_default()
}

/// Reuse the unchanged portion of each transformed opening. Inserting one
/// stone into the already ordered transformed sequence yields exactly the
/// same canonical string as sorting the complete augmented board. This is
/// deliberately not just an orbit of the base board's stabilizer.
pub(crate) struct D4AugmentationSignatures {
    size: u8,
    variants: Vec<(Symmetry, Vec<(u8, u8, u8)>, String, Vec<usize>)>,
}

impl D4AugmentationSignatures {
    pub(crate) fn new(stones: &[(Coord, Color)], size: u8) -> Self {
        let variants = Symmetry::ALL
            .into_iter()
            .map(|sym| {
                let mut transformed: Vec<_> = stones
                    .iter()
                    .map(|&(c, color)| (sym.apply(c, size), color))
                    .collect();
                transformed.sort_by_key(|&(c, color)| (c.row, c.col, color as u8));
                let mut text = String::new();
                let mut offsets = Vec::with_capacity(transformed.len());
                let mut keys = Vec::with_capacity(transformed.len());
                for (c, color) in transformed {
                    if !text.is_empty() {
                        text.push(',');
                    }
                    offsets.push(text.len());
                    keys.push((c.row, c.col, color as u8));
                    let tag = if color == Color::Black { 'B' } else { 'W' };
                    text.push_str(&format!("{tag}:{}", c.to_algebraic(size)));
                }
                (sym, keys, text, offsets)
            })
            .collect();
        Self { size, variants }
    }

    pub(crate) fn with_stone(&self, coord: Coord, color: Color) -> String {
        let mut best = None;
        let tag = if color == Color::Black { 'B' } else { 'W' };
        for (sym, keys, text, offsets) in &self.variants {
            let c = sym.apply(coord, self.size);
            let key = (c.row, c.col, color as u8);
            let index = keys.partition_point(|existing| *existing < key);
            let token = format!("{tag}:{}", c.to_algebraic(self.size));
            let sig = if keys.is_empty() {
                token
            } else {
                let mut sig = String::with_capacity(text.len() + token.len() + 1);
                if index == keys.len() {
                    sig.push_str(text);
                    sig.push(',');
                    sig.push_str(&token);
                } else {
                    let offset = offsets[index];
                    sig.push_str(&text[..offset]);
                    sig.push_str(&token);
                    sig.push(',');
                    sig.push_str(&text[offset..]);
                }
                sig
            };
            if best.as_ref().map_or(true, |value: &String| sig < *value) {
                best = Some(sig);
            }
        }
        best.unwrap_or_default()
    }
}

/// Checks whether two stone positions are equivalent under any D4 board symmetry.
pub fn positions_equivalent_d4(a: &Board, b: &Board) -> bool {
    if a.size() != b.size() || a.stone_count() != b.stone_count() {
        return false;
    }
    let (_, _, sig_a) = d4_symmetry_profile(a);
    let (_, _, sig_b) = d4_symmetry_profile(b);
    sig_a == sig_b
}

/// Validates a Swap2 3-stone opening placement sequence `(b1, w2, b3)` and ensures distinctness.
pub fn validate_swap2_three_stone_opening(
    board_size: u8,
    moves: &[Coord; 3],
) -> Result<OpeningAuditReport, CoreError> {
    let mut seen = HashSet::new();
    let mut board = Board::new(board_size, WinRule::ExactlyFive, WinRule::ExactlyFive)?;
    let colors = [Color::Black, Color::White, Color::Black];
    for (idx, &coord) in moves.iter().enumerate() {
        if coord.row >= board_size || coord.col >= board_size {
            return Err(CoreError::OutOfBounds {
                coord: (i16::from(coord.row), i16::from(coord.col)),
                board_size,
            });
        }
        if !seen.insert(coord) {
            return Err(CoreError::OccupiedSquare {
                coord,
                occupant: colors[idx.saturating_sub(1)],
            });
        }
        board.place_stone(coord, colors[idx])?;
    }
    let (stab, orbit, canonical_sig) = d4_symmetry_profile(&board);
    let matched_rif = if board_size == 15 {
        classify_rif_three_stone_opening(&board).map(|r| r.entry.name)
    } else {
        None
    };
    let mut notes = Vec::new();
    if matched_rif.is_some() {
        notes.push("Opening matches a standard 3-stone RIF pattern modulo D4 symmetry".to_string());
    }
    notes.push(format!("Orbit size under D4: {orbit} (stabilizer {stab})"));
    Ok(OpeningAuditReport {
        profile_slug: "standard-swap2".to_string(),
        protocol: OpeningProtocol::Swap2,
        stone_count: 3,
        canonical_signature: canonical_sig,
        stabilizer_order: stab,
        orbit_size: orbit,
        matched_rif_opening: matched_rif,
        compliant: true,
        notes,
    })
}

/// Validates Soosyrv-8 5th-move proposals against D4 equivalence on `board` so that no two
/// proposals produce isomorphic Black-5 positions modulo board symmetry.
pub fn validate_soosyrv_proposals_distinct(
    board: &Board,
    proposals: &[Coord],
    required_count: usize,
) -> Result<Vec<Coord>, CoreError> {
    let n = board.size();
    let mut base_stones: Vec<(Coord, Color)> = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Some(color) = board.get(coord).color() {
                base_stones.push((coord, color));
            }
        }
    }
    let signatures = D4AugmentationSignatures::new(&base_stones, n);
    let mut seen_sigs = HashSet::new();
    let mut seen_coords = HashSet::new();
    let mut accepted = Vec::with_capacity(proposals.len());

    for &cand in proposals {
        if cand.row >= n || cand.col >= n {
            return Err(CoreError::OutOfBounds {
                coord: (i16::from(cand.row), i16::from(cand.col)),
                board_size: n,
            });
        }
        if let Cell::Stone(occupant) = board.get(cand) {
            return Err(CoreError::OccupiedSquare {
                coord: cand,
                occupant,
            });
        }
        if !seen_coords.insert(cand) {
            return Err(CoreError::OpeningConstraint {
                coord: cand,
                detail: format!("duplicate proposal square {}", cand.to_algebraic(n)),
            });
        }
        let sig = signatures.with_stone(cand, Color::Black);
        if !seen_sigs.insert(sig) {
            return Err(CoreError::OpeningConstraint {
                coord: cand,
                detail: format!(
                    "proposal {} is D4-symmetry equivalent to an earlier proposal",
                    cand.to_algebraic(n)
                ),
            });
        }
        accepted.push(cand);
    }

    if required_count > 0 && accepted.len() != required_count {
        return Err(CoreError::AmbiguousRecord(format!(
            "Soosyrv-8 requires {required_count} distinct proposals, got {}",
            accepted.len()
        )));
    }
    Ok(accepted)
}

/// Filters candidate 5th moves to retain only one canonical representative per D4 orbit.
pub fn filter_distinct_d4_proposals(board: &Board, candidates: &[Coord]) -> Vec<Coord> {
    let n = board.size();
    let mut base_stones = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Some(col) = board.get(coord).color() {
                base_stones.push((coord, col));
            }
        }
    }
    let signatures = D4AugmentationSignatures::new(&base_stones, n);
    let mut seen_sigs = HashSet::new();
    let mut out = Vec::new();
    for &cand in candidates {
        if cand.row >= n || cand.col >= n || board.get(cand) != Cell::Empty {
            continue;
        }
        let sig = signatures.with_stone(cand, Color::Black);
        if seen_sigs.insert(sig) {
            out.push(cand);
        }
    }
    out
}

/// Audits any opening position against `profile` for RIF center/radius rules and D4 orbit info.
pub fn audit_opening_position(board: &Board, profile: &RuleProfile, history: &[(Coord, Color)]) -> OpeningAuditReport {
    let n = board.size();
    let (stab, orbit, canonical_sig) = d4_symmetry_profile(board);
    let mut compliant = true;
    let mut notes = Vec::new();

    if profile.opening_protocol == OpeningProtocol::Soosyrv8 && !history.is_empty() {
        let center = Coord::new(n / 2, n / 2);
        if history[0].0 != center {
            compliant = false;
            notes.push(format!(
                "Soosyrv-8 requires move 1 at center {}",
                center.to_algebraic(n)
            ));
        }
        if history.len() >= 2 {
            let dr = (history[1].0.row as i16 - center.row as i16).abs();
            let dc = (history[1].0.col as i16 - center.col as i16).abs();
            if dr > 1 || dc > 1 {
                compliant = false;
                notes.push("Soosyrv-8 requires move 2 adjacent to center (3x3 box)".to_string());
            }
        }
        if history.len() >= 3 {
            let dr = (history[2].0.row as i16 - center.row as i16).abs();
            let dc = (history[2].0.col as i16 - center.col as i16).abs();
            if dr > 2 || dc > 2 {
                compliant = false;
                notes.push("Soosyrv-8 requires move 3 within 5x5 center box".to_string());
            }
        }
    }

    let matched_rif = if n == 15 && board.stone_count() == 3 && history.len() == 3 {
        classify_rif_three_stone_opening(board).map(|r| r.entry.name)
    } else {
        None
    };

    if notes.is_empty() {
        notes.push("Opening constraints satisfied".to_string());
    }

    OpeningAuditReport {
        profile_slug: profile.slug.clone(),
        protocol: profile.opening_protocol,
        stone_count: board.stone_count() as u16,
        canonical_signature: canonical_sig,
        stabilizer_order: stab,
        orbit_size: orbit,
        matched_rif_opening: matched_rif,
        compliant,
        notes,
    }
}

/// Returns all 26 official RIF openings alongside their D4 orbit signature.
pub fn catalog_rif_openings_with_signatures() -> Vec<(RifOpeningEntry, String)> {
    rif_26_openings()
        .into_iter()
        .map(|entry| {
            let sig = canonical_stones_signature(
                &[
                    (entry.move1, Color::Black),
                    (entry.move2, Color::White),
                    (entry.move3, Color::Black),
                ],
                15,
            );
            (entry, sig)
        })
        .collect()
}


#[cfg(test)]
mod augmentation_signature_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn cached_d4_augmentation_matches_literal_signatures() {
        let mut state = 2135u32;
        let mut comparisons = 0usize;
        for size in [5u8, 9, 15, 19] {
            let cells = usize::from(size) * usize::from(size);
            for _ in 0..32 {
                let mut base = Vec::new();
                let mut candidates = Vec::new();
                for i in 0..cells {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    let coord = Coord::from_index(i, size);
                    match (state >> 24) % 4 {
                        0 => base.push((coord, Color::Black)),
                        1 => base.push((coord, Color::White)),
                        _ => candidates.push(coord),
                    }
                }
                let cached = D4AugmentationSignatures::new(&base, size);
                for &coord in &candidates {
                    for color in [Color::Black, Color::White] {
                        let mut augmented = base.clone();
                        augmented.push((coord, color));
                        assert_eq!(
                            cached.with_stone(coord, color),
                            canonical_stones_signature(&augmented, size)
                        );
                        comparisons += 1;
                    }
                }
            }
        }
        assert!(comparisons > 20000);
        let size = 19;
        let base = (0..72)
            .map(|i| (Coord::from_index(i, size), if i % 2 == 0 { Color::Black } else { Color::White }))
            .collect::<Vec<_>>();
        let candidates = (72..361).map(|i| Coord::from_index(i, size)).collect::<Vec<_>>();
        let literal = || {
            candidates.iter().map(|&coord| {
                let mut augmented = base.clone();
                augmented.push((coord, Color::Black));
                canonical_stones_signature(&augmented, size)
            }).collect::<Vec<_>>()
        };
        let shared = || {
            let cached = D4AugmentationSignatures::new(&base, size);
            candidates.iter().map(|&coord| cached.with_stone(coord, Color::Black)).collect::<Vec<_>>()
        };
        let mut literal_times = Vec::new();
        let mut shared_times = Vec::new();
        for i in 0..5 {
            let (expected, actual) = if i % 2 == 0 {
                let start = Instant::now();
                let expected = literal();
                literal_times.push(start.elapsed().as_micros());
                let start = Instant::now();
                let actual = shared();
                shared_times.push(start.elapsed().as_micros());
                (expected, actual)
            } else {
                let start = Instant::now();
                let actual = shared();
                shared_times.push(start.elapsed().as_micros());
                let start = Instant::now();
                let expected = literal();
                literal_times.push(start.elapsed().as_micros());
                (expected, actual)
            };
            assert_eq!(actual, expected);
        }
        literal_times.sort_unstable();
        shared_times.sort_unstable();
        let old_transforms = 8 * (base.len() + 1) * candidates.len();
        let shared_transforms = 8 * (base.len() + candidates.len());
        assert_eq!((old_transforms, shared_transforms), (168776, 2888));
        println!("D4 augmentation: {comparisons} literal signature comparisons; {old_transforms} original transforms vs {shared_transforms} cached; median native microseconds {} vs {}", literal_times[2], shared_times[2]);
    }
}
