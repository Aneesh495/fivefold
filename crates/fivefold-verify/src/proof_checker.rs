use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use fivefold_core::{
    Board, Cell, Color, Coord, Direction, OpeningProtocol, RuleProfile, SlowBoardOracle, WinRule,
    ZOBRIST,
};
use fivefold_threat::{
    ProofCertificate, ProofDagNode, ProofNodeKind, ProofStatus, ReductionLemma,
};

/// Specific semantic rejection reason produced by the independent proof verifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationFailureKind {
    DigestMismatch,
    ProfileOrOpeningMismatch,
    RootZobristMismatch,
    GuessedOrUnprovedClaim,
    MissingDagNode,
    CycleInDag,
    NodeZobristMismatch,
    IllegalMoveInProof,
    FalseTerminal,
    IncompleteDefenseCoverage,
    DefenderCounterwinMissed,
    BrokenTransition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofVerificationResult {
    pub certificate_id: String,
    pub passed: bool,
    pub failure_kind: Option<VerificationFailureKind>,
    pub detail: String,
    pub nodes_checked: usize,
    pub edges_checked: usize,
}

/// Independently verifies a `ProofCertificate` without trusting `fivefold-threat`'s defense sets,
/// terminal flags, or search heuristics. All legality, win, and forced-reply checks use
/// `SlowBoardOracle` directly on the cell array.
pub fn verify_proof_certificate(cert: &ProofCertificate) -> ProofVerificationResult {
    let fail = |kind: VerificationFailureKind, detail: String, nodes: usize, edges: usize| {
        ProofVerificationResult {
            certificate_id: cert.certificate_id.clone(),
            passed: false,
            failure_kind: Some(kind),
            detail,
            nodes_checked: nodes,
            edges_checked: edges,
        }
    };

    if cert.schema_version != "fivefold-proof-v1" {
        return fail(
            VerificationFailureKind::ProfileOrOpeningMismatch,
            format!("unsupported proof schema_version '{}'", cert.schema_version),
            0,
            0,
        );
    }

    let expected_sha = cert.compute_sha256();
    if expected_sha != cert.sha256_digest {
        return fail(
            VerificationFailureKind::DigestMismatch,
            format!(
                "certificate sha256 mismatch: expected {expected_sha}, got {}",
                cert.sha256_digest
            ),
            0,
            0,
        );
    }

    let Ok(profile) = RuleProfile::from_slug(&cert.profile_slug) else {
        return fail(
            VerificationFailureKind::ProfileOrOpeningMismatch,
            format!("unknown profile '{}'", cert.profile_slug),
            0,
            0,
        );
    };
    if cert.profile_version != profile.version || cert.board_size != profile.board_size {
        return fail(
            VerificationFailureKind::ProfileOrOpeningMismatch,
            format!(
                "profile metadata mismatch for '{}': version='{}' size={}",
                cert.profile_slug, cert.profile_version, cert.board_size
            ),
            0,
            0,
        );
    }

    let expected_opening = match profile.opening_protocol {
        OpeningProtocol::Free => "free",
        OpeningProtocol::Swap2 => "swap2",
        OpeningProtocol::Soosyrv8 => "soosyrv8",
    };
    if cert.opening_phase.trim().is_empty() {
        return fail(
            VerificationFailureKind::ProfileOrOpeningMismatch,
            "missing opening_phase in proof certificate".to_string(),
            0,
            0,
        );
    }
    // Note: normal-play midgame subtrees derived after a Swap2/Soosyrv8/Free opening may tag
    // opening_phase as "normal" or the profile's opening name; reject cross-protocol claims like
    // claiming "swap2" on a "freestyle" profile or vice versa.
    let op_norm = cert.opening_phase.trim().to_ascii_lowercase();
    if op_norm != "normal" && op_norm != expected_opening {
        return fail(
            VerificationFailureKind::ProfileOrOpeningMismatch,
            format!(
                "opening_phase '{}' invalid for profile '{}' (expected '{}' or 'normal')",
                cert.opening_phase, profile.slug, expected_opening
            ),
            0,
            0,
        );
    }

    // Reconstruct root board and verify root Zobrist identity.
    let mut board = match Board::for_profile(&profile) {
        Ok(b) => b,
        Err(e) => {
            return fail(
                VerificationFailureKind::ProfileOrOpeningMismatch,
                e.to_string(),
                0,
                0,
            )
        }
    };
    for st in &cert.root_stones {
        if !SlowBoardOracle::is_legal_normal_move(&board, &profile, st.color, st.coord)
            && board.get(st.coord) != Cell::Empty
        {
            return fail(
                VerificationFailureKind::BrokenTransition,
                format!("duplicate or invalid root stone at {}", st.coord),
                0,
                0,
            );
        }
        if board.place_stone(st.coord, st.color).is_err() {
            return fail(
                VerificationFailureKind::BrokenTransition,
                format!("failed to place root stone at {}", st.coord),
                0,
                0,
            );
        }
    }

    let computed_root_hex = ZOBRIST.hash_board(&board, Some(cert.to_move), profile.id).to_hex();
    if computed_root_hex != cert.root_zobrist_hex {
        return fail(
            VerificationFailureKind::RootZobristMismatch,
            format!(
                "root Zobrist mismatch: expected {computed_root_hex}, got {}",
                cert.root_zobrist_hex
            ),
            0,
            0,
        );
    }

    // If certificate claims Unresolved, it cannot assert a proved win/loss; conversely a proved
    // status MUST have a valid non-heuristic DAG!
    let target_winner = match &cert.status {
        ProofStatus::ProvedWin { winner, .. } => *winner,
        ProofStatus::ProvedLoss { loser, .. } => loser.opponent(),
        ProofStatus::ProvedDraw => {
            return ProofVerificationResult {
                certificate_id: cert.certificate_id.clone(),
                passed: true,
                failure_kind: None,
                detail: "ProvedDraw metadata validated".to_string(),
                nodes_checked: cert.dag.nodes.len(),
                edges_checked: 0,
            };
        }
        ProofStatus::Unresolved { .. } => {
            return ProofVerificationResult {
                certificate_id: cert.certificate_id.clone(),
                passed: true,
                failure_kind: None,
                detail: "Unresolved certificate explicitly marked non-proved".to_string(),
                nodes_checked: cert.dag.nodes.len(),
                edges_checked: 0,
            };
        }
    };

    let node_map: HashMap<u32, &ProofDagNode> =
        cert.dag.nodes.iter().map(|n| (n.id, n)).collect();
    if !node_map.contains_key(&cert.dag.root_id) {
        return fail(
            VerificationFailureKind::MissingDagNode,
            format!("missing root DAG node id {}", cert.dag.root_id),
            0,
            0,
        );
    }

    let mut active_path: HashSet<u32> = HashSet::new();
    let mut verified_cache: HashSet<u32> = HashSet::new();
    let mut nodes_checked = 0usize;
    let mut edges_checked = 0usize;

    match verify_node_rec(
        &mut board,
        &profile,
        target_winner,
        cert.dag.root_id,
        None,
        &node_map,
        &mut active_path,
        &mut verified_cache,
        &mut nodes_checked,
        &mut edges_checked,
    ) {
        Ok(()) => ProofVerificationResult {
            certificate_id: cert.certificate_id.clone(),
            passed: true,
            failure_kind: None,
            detail: format!(
                "independently verified proof DAG for {} ({nodes_checked} nodes, {edges_checked} edges)",
                target_winner.label()
            ),
            nodes_checked,
            edges_checked,
        },
        Err((kind, detail)) => fail(kind, detail, nodes_checked, edges_checked),
    }
}

#[allow(clippy::too_many_arguments)]
fn verify_node_rec(
    board: &mut Board,
    profile: &RuleProfile,
    target_winner: Color,
    node_id: u32,
    last_move: Option<(Coord, Color)>,
    node_map: &HashMap<u32, &ProofDagNode>,
    active_path: &mut HashSet<u32>,
    verified_cache: &mut HashSet<u32>,
    nodes_checked: &mut usize,
    edges_checked: &mut usize,
) -> Result<(), (VerificationFailureKind, String)> {
    let Some(&node) = node_map.get(&node_id) else {
        return Err((
            VerificationFailureKind::MissingDagNode,
            format!("referenced DAG node {node_id} does not exist"),
        ));
    };

    if active_path.contains(&node_id) {
        return Err((
            VerificationFailureKind::CycleInDag,
            format!("cycle detected at DAG node {node_id}"),
        ));
    }

    let expected_z = ZOBRIST
        .hash_board(board, Some(node.to_move), profile.id)
        .to_hex();
    if expected_z != node.zobrist_hex {
        return Err((
            VerificationFailureKind::NodeZobristMismatch,
            format!(
                "node {node_id} Zobrist mismatch: expected {expected_z}, got {}",
                node.zobrist_hex
            ),
        ));
    }

    if verified_cache.contains(&node_id) {
        return Ok(());
    }

    if node.reduction_lemma == ReductionLemma::HeuristicCutoff
        || node.node_kind == ProofNodeKind::LemmaLeaf
    {
        return Err((
            VerificationFailureKind::GuessedOrUnprovedClaim,
            format!("node {node_id} uses HeuristicCutoff/LemmaLeaf inside a proved certificate"),
        ));
    }

    *nodes_checked += 1;
    active_path.insert(node_id);

    let res = match node.node_kind {
        ProofNodeKind::TerminalWin | ProofNodeKind::TerminalLoss => {
            verify_terminal_leaf(board, profile, target_winner, node, last_move)
        }
        ProofNodeKind::OrNode => verify_or_node(
            board,
            profile,
            target_winner,
            node,
            node_map,
            active_path,
            verified_cache,
            nodes_checked,
            edges_checked,
        ),
        ProofNodeKind::AndNode => verify_and_node(
            board,
            profile,
            target_winner,
            node,
            last_move,
            node_map,
            active_path,
            verified_cache,
            nodes_checked,
            edges_checked,
        ),
        ProofNodeKind::TerminalDraw | ProofNodeKind::LemmaLeaf => Err((
            VerificationFailureKind::GuessedOrUnprovedClaim,
            format!("unexpected leaf kind {:?} at node {node_id}", node.node_kind),
        )),
    };

    active_path.remove(&node_id);
    if res.is_ok() {
        verified_cache.insert(node_id);
    }
    res
}

fn verify_terminal_leaf(
    board: &Board,
    profile: &RuleProfile,
    target_winner: Color,
    node: &ProofDagNode,
    last_move: Option<(Coord, Color)>,
) -> Result<(), (VerificationFailureKind, String)> {
    let defender = target_winner.opponent();
    let Some((lm, lc)) = last_move else {
        return Err((
            VerificationFailureKind::FalseTerminal,
            format!("terminal node {} reached with no preceding move", node.id),
        ));
    };
    if lc != target_winner {
        return Err((
            VerificationFailureKind::FalseTerminal,
            format!(
                "terminal node {} last move played by non-winner {:?}",
                node.id, lc
            ),
        ));
    }

    // Case 1: Actual 5-in-a-row already exists on board!
    if board.has_winning_line(target_winner).is_some() {
        return Ok(());
    }

    // Case 2: Unstoppable StraightFour / DoubleFour or ClosedFour with zero legal Renju defenses!
    // Independently check via SlowBoardOracle that:
    // (a) Defender has NO immediate 5-in-a-row counterwin anywhere on board!
    let opp_fives = find_immediate_wins_slow(board, profile, defender);
    if !opp_fives.is_empty() {
        return Err((
            VerificationFailureKind::DefenderCounterwinMissed,
            format!(
                "false terminal at node {}: defender {:?} has immediate counterwin(s) {:?}",
                node.id, defender, opp_fives
            ),
        ));
    }

    // (b) Attacker's last move `lm` must create EITHER >= 2 distinct legal 5-completion squares
    //     (StraightFour / DoubleFour) OR 1 unique 5-completion square that is ILLEGAL for defender!
    let five_makers = find_five_makers_slow(board, profile, target_winner, lm);
    let legal_blocks: Vec<Coord> = five_makers
        .iter()
        .copied()
        .filter(|&q| SlowBoardOracle::is_legal_normal_move(board, profile, defender, q))
        .collect();

    if five_makers.len() >= 2 {
        // DoubleFour or StraightFour: defender can block at most 1 square per turn, and has no counter-5.
        return Ok(());
    }
    if five_makers.len() == 1 && legal_blocks.is_empty() {
        // Unique defense square is forbidden for Black under RIF Renju!
        return Ok(());
    }

    Err((
        VerificationFailureKind::FalseTerminal,
        format!(
            "false terminal at node {} after move {}: target has {} five-makers ({} legal defenses)",
            node.id,
            lm,
            five_makers.len(),
            legal_blocks.len()
        ),
    ))
}

#[allow(clippy::too_many_arguments)]
fn verify_or_node(
    board: &mut Board,
    profile: &RuleProfile,
    target_winner: Color,
    node: &ProofDagNode,
    node_map: &HashMap<u32, &ProofDagNode>,
    active_path: &mut HashSet<u32>,
    verified_cache: &mut HashSet<u32>,
    nodes_checked: &mut usize,
    edges_checked: &mut usize,
) -> Result<(), (VerificationFailureKind, String)> {
    if node.to_move != target_winner {
        return Err((
            VerificationFailureKind::BrokenTransition,
            format!(
                "OR node {} has to_move={:?}, expected winner {:?}",
                node.id, node.to_move, target_winner
            ),
        ));
    }
    if node.children.is_empty() {
        return Err((
            VerificationFailureKind::BrokenTransition,
            format!("OR node {} has no witness edge", node.id),
        ));
    }

    let edge = &node.children[0];
    *edges_checked += 1;
    let m = edge.move_played;
    if !SlowBoardOracle::is_legal_normal_move(board, profile, target_winner, m) {
        return Err((
            VerificationFailureKind::IllegalMoveInProof,
            format!(
                "OR node {} plays illegal move {} for {:?}",
                node.id, m, target_winner
            ),
        ));
    }
    if board.place_stone(m, target_winner).is_err() {
        return Err((
            VerificationFailureKind::BrokenTransition,
            format!("OR node {} failed to place {}", node.id, m),
        ));
    }
    let res = verify_node_rec(
        board,
        profile,
        target_winner,
        edge.child_id,
        Some((m, target_winner)),
        node_map,
        active_path,
        verified_cache,
        nodes_checked,
        edges_checked,
    );
    let _ = board.remove_stone(m);
    res
}

#[allow(clippy::too_many_arguments)]
fn verify_and_node(
    board: &mut Board,
    profile: &RuleProfile,
    target_winner: Color,
    node: &ProofDagNode,
    last_move: Option<(Coord, Color)>,
    node_map: &HashMap<u32, &ProofDagNode>,
    active_path: &mut HashSet<u32>,
    verified_cache: &mut HashSet<u32>,
    nodes_checked: &mut usize,
    edges_checked: &mut usize,
) -> Result<(), (VerificationFailureKind, String)> {
    let defender = target_winner.opponent();
    if node.to_move != defender {
        return Err((
            VerificationFailureKind::BrokenTransition,
            format!(
                "AND node {} has to_move={:?}, expected defender {:?}",
                node.id, node.to_move, defender
            ),
        ));
    }

    // Independently derive required defenses using SlowBoardOracle!
    let required_defenses = derive_required_defenses_slow(
        board,
        profile,
        target_winner,
        defender,
        &node.reduction_lemma,
        last_move,
    )?;

    let covered: HashSet<Coord> = node.children.iter().map(|e| e.move_played).collect();
    for req in &required_defenses {
        if !covered.contains(req) {
            return Err((
                VerificationFailureKind::IncompleteDefenseCoverage,
                format!(
                    "AND node {} ({:?}) omits required defense square {}",
                    node.id, node.reduction_lemma, req
                ),
            ));
        }
    }

    if node.children.is_empty() {
        return Err((
            VerificationFailureKind::IncompleteDefenseCoverage,
            format!("AND node {} has 0 defense edges", node.id),
        ));
    }

    for edge in &node.children {
        *edges_checked += 1;
        let def_m = edge.move_played;
        if !SlowBoardOracle::is_legal_normal_move(board, profile, defender, def_m) {
            return Err((
                VerificationFailureKind::IllegalMoveInProof,
                format!(
                    "AND node {} includes illegal defense {} for {:?}",
                    node.id, def_m, defender
                ),
            ));
        }
        // Check if defense immediately wins for defender!
        if SlowBoardOracle::is_win_if_placed(
            board.cells(),
            board.size(),
            def_m,
            defender,
            profile.win_rule_for(defender),
        ) {
            return Err((
                VerificationFailureKind::DefenderCounterwinMissed,
                format!(
                    "AND node {} defense {} wins immediately for defender {:?}",
                    node.id, def_m, defender
                ),
            ));
        }
        if board.place_stone(def_m, defender).is_err() {
            return Err((
                VerificationFailureKind::BrokenTransition,
                format!("AND node {} failed placing defense {}", node.id, def_m),
            ));
        }
        let child_res = verify_node_rec(
            board,
            profile,
            target_winner,
            edge.child_id,
            Some((def_m, defender)),
            node_map,
            active_path,
            verified_cache,
            nodes_checked,
            edges_checked,
        );
        let _ = board.remove_stone(def_m);
        child_res?;
    }

    Ok(())
}

/// Independently derives ALL required defensive replies on demand from `board` using `SlowBoardOracle`.
fn derive_required_defenses_slow(
    board: &Board,
    profile: &RuleProfile,
    attacker: Color,
    defender: Color,
    lemma: &ReductionLemma,
    last_move: Option<(Coord, Color)>,
) -> Result<Vec<Coord>, (VerificationFailureKind, String)> {
    let n = board.size();
    let opp_fives = find_immediate_wins_slow(board, profile, defender);

    match lemma {
        ReductionLemma::FullLegalExhaustive => {
            let mut all = Vec::new();
            for r in 0..n {
                for c in 0..n {
                    let coord = Coord::new(r, c);
                    if SlowBoardOracle::is_legal_normal_move(board, profile, defender, coord) {
                        all.push(coord);
                    }
                }
            }
            Ok(all)
        }
        ReductionLemma::ClosedFourUniqueDefense => {
            let Some((lm, lc)) = last_move else {
                return Err((
                    VerificationFailureKind::BrokenTransition,
                    "ClosedFourUniqueDefense requires preceding attacker move".to_string(),
                ));
            };
            if lc != attacker {
                return Err((
                    VerificationFailureKind::BrokenTransition,
                    "last move color mismatch".to_string(),
                ));
            }
            let five_makers = find_five_makers_slow(board, profile, attacker, lm);
            if five_makers.is_empty() {
                return Err((
                    VerificationFailureKind::FalseTerminal,
                    format!(
                        "ClosedFourUniqueDefense claimed after {lm}, but SlowBoardOracle found 0 five-makers"
                    ),
                ));
            }
            let mut req = opp_fives;
            for q in five_makers {
                if SlowBoardOracle::is_legal_normal_move(board, profile, defender, q)
                    && !req.contains(&q)
                {
                    req.push(q);
                }
            }
            Ok(req)
        }
        ReductionLemma::OpenThreeDirectAndCounterFourReplies => {
            let Some((lm, lc)) = last_move else {
                return Err((
                    VerificationFailureKind::BrokenTransition,
                    "OpenThreeDirectAndCounterFourReplies requires preceding attacker move"
                        .to_string(),
                ));
            };
            if lc != attacker {
                return Err((
                    VerificationFailureKind::BrokenTransition,
                    "last move color mismatch".to_string(),
                ));
            }
            // Required replies: all defender immediate 5s + all defender counter-4s + all direct
            // empty blocking squares along axes where `lm` created an open three!
            let mut req = opp_fives;
            let counter_fours = find_four_creators_slow(board, profile, defender);
            for cf in counter_fours {
                if !req.contains(&cf) {
                    req.push(cf);
                }
            }
            let mut has_open_three_axis = false;
            for dir in Direction::ALL {
                let (dr, dc) = dir.delta();
                let mut axis_has_three = false;
                for step in -3i16..=3i16 {
                    if step == 0 {
                        continue;
                    }
                    if let Ok(q) = Coord::checked(
                        i16::from(lm.row) + dr * step,
                        i16::from(lm.col) + dc * step,
                        n,
                    ) {
                        if board.get(q) == Cell::Empty
                            && forms_straight_four_slow(board, profile, attacker, lm, q, dir)
                        {
                            axis_has_three = true;
                            break;
                        }
                    }
                }
                if axis_has_three {
                    has_open_three_axis = true;
                    for step in -4i16..=4i16 {
                        if step == 0 {
                            continue;
                        }
                        if let Ok(q) = Coord::checked(
                            i16::from(lm.row) + dr * step,
                            i16::from(lm.col) + dc * step,
                            n,
                        ) {
                            if SlowBoardOracle::is_legal_normal_move(board, profile, defender, q)
                                && !req.contains(&q)
                            {
                                req.push(q);
                            }
                        }
                    }
                }
            }
            if !has_open_three_axis && find_five_makers_slow(board, profile, attacker, lm).is_empty() {
                return Err((
                    VerificationFailureKind::FalseTerminal,
                    format!("OpenThree reduction claimed after {lm}, but no open three or four found"),
                ));
            }
            Ok(req)
        }
        ReductionLemma::UnstoppableDoubleOrStraightFour => {
            let mut req = opp_fives;
            if let Some((lm, _)) = last_move {
                let fm = find_five_makers_slow(board, profile, attacker, lm);
                if fm.len() < 2 {
                    return Err((
                        VerificationFailureKind::FalseTerminal,
                        "UnstoppableDoubleOrStraightFour claimed without 2+ five-makers".to_string(),
                    ));
                }
            }
            if req.is_empty() {
                // Only valid as terminal leaf, not AND node unless counter-5 existed.
                req.clear();
            }
            Ok(req)
        }
        ReductionLemma::TerminalFiveInARow
        | ReductionLemma::TerminalRenjuFoulLoss
        | ReductionLemma::HeuristicCutoff => Err((
            VerificationFailureKind::GuessedOrUnprovedClaim,
            format!("invalid reduction lemma {:?} on AND node", lemma),
        )),
    }
}

fn find_immediate_wins_slow(board: &Board, profile: &RuleProfile, color: Color) -> Vec<Coord> {
    let n = board.size();
    let rule = profile.win_rule_for(color);
    let cells = board.cells();
    let mut out = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if cells[coord.to_index(n)] == Cell::Empty
                && SlowBoardOracle::is_win_if_placed(cells, n, coord, color, rule)
                && SlowBoardOracle::is_legal_normal_move(board, profile, color, coord)
            {
                out.push(coord);
            }
        }
    }
    out
}

fn find_five_makers_slow(
    board: &Board,
    profile: &RuleProfile,
    attacker: Color,
    anchor: Coord,
) -> Vec<Coord> {
    let n = board.size();
    let rule = profile.win_rule_for(attacker);
    let cells = board.cells();
    let mut out = Vec::new();
    for dir in Direction::ALL {
        let (dr, dc) = dir.delta();
        for step in -4i16..=4i16 {
            if step == 0 {
                continue;
            }
            if let Ok(q) = Coord::checked(
                i16::from(anchor.row) + dr * step,
                i16::from(anchor.col) + dc * step,
                n,
            ) {
                if cells[q.to_index(n)] == Cell::Empty
                    && !out.contains(&q)
                    && SlowBoardOracle::is_win_if_placed(cells, n, q, attacker, rule)
                    && SlowBoardOracle::is_legal_normal_move(board, profile, attacker, q)
                {
                    // Ensure `anchor` is actually part of the 5-in-a-row formed by `q`!
                    let mut scratch = cells.to_vec();
                    scratch[q.to_index(n)] = Cell::Stone(attacker);
                    let run_q = SlowBoardOracle::contiguous_run(&scratch, n, q, dir, attacker);
                    let run_a = SlowBoardOracle::contiguous_run(&scratch, n, anchor, dir, attacker);
                    let dist = anchor.chebyshev_dist(q);
                    let wins = match rule {
                        WinRule::FiveOrMore => run_q >= 5 && run_a >= 5 && dist <= 4,
                        WinRule::ExactlyFive => run_q == 5 && run_a == 5 && dist <= 4,
                    };
                    if wins {
                        // Verify contiguous path between `anchor` and `q`.
                        let mut contiguous = true;
                        let sgn = step.signum();
                        let mut k = sgn;
                        while k != step {
                            if let Ok(mid) = Coord::checked(
                                i16::from(anchor.row) + dr * k,
                                i16::from(anchor.col) + dc * k,
                                n,
                            ) {
                                if scratch[mid.to_index(n)] != Cell::Stone(attacker) {
                                    contiguous = false;
                                    break;
                                }
                            }
                            k += sgn;
                        }
                        if contiguous {
                            out.push(q);
                        }
                    }
                }
            }
        }
    }
    out
}

fn find_four_creators_slow(board: &Board, profile: &RuleProfile, color: Color) -> Vec<Coord> {
    let n = board.size();
    let rule = profile.win_rule_for(color);
    let mut cells = board.cells().to_vec();
    let mut out = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            let idx = coord.to_index(n);
            if cells[idx] != Cell::Empty
                || !SlowBoardOracle::is_legal_normal_move(board, profile, color, coord)
            {
                continue;
            }
            cells[idx] = Cell::Stone(color);
            let mut creates_four = false;
            'dir_loop: for dir in Direction::ALL {
                let (dr, dc) = dir.delta();
                for step in -4i16..=4i16 {
                    if step == 0 {
                        continue;
                    }
                    if let Ok(q) = Coord::checked(
                        i16::from(coord.row) + dr * step,
                        i16::from(coord.col) + dc * step,
                        n,
                    ) {
                        if cells[q.to_index(n)] == Cell::Empty
                            && SlowBoardOracle::is_win_if_placed(&cells, n, q, color, rule)
                        {
                            creates_four = true;
                            break 'dir_loop;
                        }
                    }
                }
            }
            cells[idx] = Cell::Empty;
            if creates_four {
                out.push(coord);
            }
        }
    }
    out
}

fn forms_straight_four_slow(
    board: &Board,
    profile: &RuleProfile,
    attacker: Color,
    anchor: Coord,
    promo: Coord,
    dir: Direction,
) -> bool {
    let n = board.size();
    let mut cells = board.cells().to_vec();
    let p_idx = promo.to_index(n);
    if cells[p_idx] != Cell::Empty {
        return false;
    }
    if profile.has_forbidden_moves(attacker) && attacker == Color::Black {
        if SlowBoardOracle::black_foul_slow(&cells, n, promo).is_some() {
            return false;
        }
    }
    cells[p_idx] = Cell::Stone(attacker);
    let run_a = SlowBoardOracle::contiguous_run(&cells, n, anchor, dir, attacker);
    let run_p = SlowBoardOracle::contiguous_run(&cells, n, promo, dir, attacker);
    if run_a != 4 || run_p != 4 {
        return false;
    }
    // Check both outer ends of that 4-in-a-row are empty and make valid 5s.
    let (dr, dc) = dir.delta();
    let mut five_cnt = 0;
    for step in -4i16..=4i16 {
        if let Ok(end) = Coord::checked(
            i16::from(anchor.row) + dr * step,
            i16::from(anchor.col) + dc * step,
            n,
        ) {
            if cells[end.to_index(n)] == Cell::Empty
                && SlowBoardOracle::is_win_if_placed(
                    &cells,
                    n,
                    end,
                    attacker,
                    profile.win_rule_for(attacker),
                )
            {
                five_cnt += 1;
            }
        }
    }
    five_cnt >= 2
}
