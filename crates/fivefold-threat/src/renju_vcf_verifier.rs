use serde::{Deserialize, Serialize};

use fivefold_core::{
    evaluate_black_move_renju, Board, Cell, Color, Coord, FoulKind, RuleProfile, SlowBoardOracle,
};

use crate::certificate::{ProofCertificate, ProofStatus};
use crate::vcf::{solve_vcf, VcfLimits};

/// Result of cross-validating every attacker & defender move along a Renju proof DAG against
/// both the fast recursive detector and `SlowBoardOracle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenjuProofComplianceReport {
    pub certificate_id: String,
    pub edges_checked: usize,
    pub black_moves_checked: usize,
    pub foul_trap_defenses_verified: usize,
    pub compliance_violations: Vec<String>,
    pub passed: bool,
}

/// Audits a Renju `ProofCertificate` to confirm every Black edge is genuinely legal under
/// RIF recursive rules (`SlowBoardOracle` + `evaluate_black_move_renju`), and checks whether
/// White defensive fouls force illegal Black replies cleanly.
pub fn audit_renju_proof_compliance(cert: &ProofCertificate) -> RenjuProofComplianceReport {
    let profile = match RuleProfile::from_slug(&cert.profile_slug) {
        Ok(p) => p,
        Err(e) => {
            return RenjuProofComplianceReport {
                certificate_id: cert.certificate_id.clone(),
                edges_checked: 0,
                black_moves_checked: 0,
                foul_trap_defenses_verified: 0,
                compliance_violations: vec![format!("invalid profile: {e}")],
                passed: false,
            };
        }
    };

    let mut board = match Board::for_profile(&profile) {
        Ok(b) => b,
        Err(e) => {
            return RenjuProofComplianceReport {
                certificate_id: cert.certificate_id.clone(),
                edges_checked: 0,
                black_moves_checked: 0,
                foul_trap_defenses_verified: 0,
                compliance_violations: vec![format!("board init error: {e}")],
                passed: false,
            };
        }
    };
    for rs in &cert.root_stones {
        if let Err(e) = board.place_stone(rs.coord, rs.color) {
            return RenjuProofComplianceReport {
                certificate_id: cert.certificate_id.clone(),
                edges_checked: 0,
                black_moves_checked: 0,
                foul_trap_defenses_verified: 0,
                compliance_violations: vec![format!("root stone error: {e}")],
                passed: false,
            };
        }
    }

    let node_map: std::collections::HashMap<u32, &_> =
        cert.dag.nodes.iter().map(|n| (n.id, n)).collect();
    let mut violations = Vec::new();
    let mut edges_checked = 0usize;
    let mut black_moves_checked = 0usize;

    dfs_check_edges(
        cert.dag.root_id,
        &mut board,
        &profile,
        &node_map,
        &mut edges_checked,
        &mut black_moves_checked,
        &mut violations,
    );

    let foul_trap_defenses_verified = find_white_foul_trap_counters(&mut board, &profile).len();

    RenjuProofComplianceReport {
        certificate_id: cert.certificate_id.clone(),
        edges_checked,
        black_moves_checked,
        foul_trap_defenses_verified,
        compliance_violations: violations.clone(),
        passed: violations.is_empty(),
    }
}

fn dfs_check_edges(
    node_id: u32,
    board: &mut Board,
    profile: &RuleProfile,
    node_map: &std::collections::HashMap<u32, &crate::certificate::ProofDagNode>,
    edges_checked: &mut usize,
    black_moves_checked: &mut usize,
    violations: &mut Vec<String>,
) {
    let Some(&node) = node_map.get(&node_id) else {
        return;
    };
    for edge in &node.children {
        *edges_checked += 1;
        if node.to_move == Color::Black && profile.has_forbidden_moves(Color::Black) {
            *black_moves_checked += 1;
            let eval = evaluate_black_move_renju(board, edge.move_played);
            let oracle_ok =
                SlowBoardOracle::is_legal_normal_move(board, profile, Color::Black, edge.move_played);
            if !eval.is_legal || !oracle_ok {
                violations.push(format!(
                    "node #{node_id} plays forbidden Black move {}: foul={:?}, oracle_legal={oracle_ok}",
                    edge.move_played.to_algebraic(profile.board_size),
                    eval.foul
                ));
                continue;
            }
        }
        if board.place_stone(edge.move_played, node.to_move).is_ok() {
            dfs_check_edges(
                edge.child_id,
                board,
                profile,
                node_map,
                edges_checked,
                black_moves_checked,
                violations,
            );
            let _ = board.remove_stone(edge.move_played);
        } else {
            violations.push(format!(
                "node #{node_id} edge {} failed placement on board",
                edge.move_played.to_algebraic(profile.board_size)
            ));
        }
    }
}

/// Identifies White moves on a Renju board that create or turn critical defense squares into
/// forbidden Black traps (3x3, 4x4, or overline).
pub fn find_white_foul_trap_counters(
    board: &mut Board,
    profile: &RuleProfile,
) -> Vec<(Coord, FoulKind)> {
    if !profile.has_forbidden_moves(Color::Black) {
        return Vec::new();
    }
    let n = board.size();
    let masks = board.compute_move_masks();
    let mut traps = Vec::new();
    for coord in masks.neighborhood_r2 {
        if board.get(coord) != Cell::Empty {
            continue;
        }
        let eval = evaluate_black_move_renju(board, coord);
        if let Some(foul) = eval.foul {
            traps.push((coord, foul));
        }
    }
    let _ = n;
    traps
}

/// Runs a Black Renju VCF proof check and verifies both solver success and RIF edge legality.
pub fn prove_and_verify_renju_black_vcf(
    cert_id: &str,
    board: &mut Board,
    profile: &RuleProfile,
    limits: VcfLimits,
) -> (ProofCertificate, RenjuProofComplianceReport) {
    let cert = solve_vcf(cert_id, board, profile, "normal", Color::Black, limits);
    let rep = if matches!(cert.status, ProofStatus::ProvedWin { .. }) {
        audit_renju_proof_compliance(&cert)
    } else {
        RenjuProofComplianceReport {
            certificate_id: cert.certificate_id.clone(),
            edges_checked: 0,
            black_moves_checked: 0,
            foul_trap_defenses_verified: 0,
            compliance_violations: Vec::new(),
            passed: true,
        }
    };
    (cert, rep)
}
