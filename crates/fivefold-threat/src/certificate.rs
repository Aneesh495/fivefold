use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use fivefold_core::{Action, Color, Coord};

use crate::threat::{ReductionLemma, ThreatCategory};

/// Outcome of a threat search or DFPN proof attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ProofStatus {
    /// Exact forced win proved under the pinned rule profile.
    ProvedWin {
        winner: Color,
        depth_bound: usize,
        winning_move: Option<Coord>,
    },
    /// Exact forced loss proved under the pinned rule profile.
    ProvedLoss {
        loser: Color,
        depth_bound: usize,
    },
    /// Exact game-theoretic draw proved (e.g., exhaustive small-board solve).
    ProvedDraw,
    /// Search reached its resource/depth bound without certifying an outcome.
    Unresolved {
        reason: UnresolvedReason,
        nodes_explored: u64,
        best_heuristic_move: Option<Coord>,
    },
}

impl ProofStatus {
    pub fn is_proved(&self) -> bool {
        !matches!(self, Self::Unresolved { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedReason {
    NodeBudgetExhausted,
    TimeBudgetExhausted,
    DepthLimitReached,
    ThreatSpaceExhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Vcf,
    Vct,
    DfpnExhaustive,
    DfpnThreatFocused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProofNodeKind {
    OrNode,
    AndNode,
    TerminalWin,
    TerminalLoss,
    TerminalDraw,
    LemmaLeaf,
}

/// Directed edge in the proof DAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofEdge {
    pub move_played: Coord,
    pub child_id: u32,
    pub threat_category: Option<ThreatCategory>,
    pub opponent_counterwin_checked: bool,
}

/// Single node in a deduplicated proof DAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofDagNode {
    pub id: u32,
    pub zobrist_hex: String,
    pub to_move: Color,
    pub node_kind: ProofNodeKind,
    pub reduction_lemma: ReductionLemma,
    pub selected_move: Option<Coord>,
    pub children: Vec<ProofEdge>,
    pub proof_number: u32,
    pub disproof_number: u32,
}

/// Deduplicated DAG representing a winning or losing strategy certificate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofDag {
    pub root_id: u32,
    pub nodes: Vec<ProofDagNode>,
}

/// Initial stone placement on the root board of a proof certificate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootStone {
    pub coord: Coord,
    pub color: Color,
}

/// Self-contained, hash-addressed tactical or game-theoretic proof certificate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofCertificate {
    pub schema_version: String,
    pub certificate_id: String,
    pub profile_slug: String,
    pub profile_version: String,
    pub opening_phase: String,
    pub board_size: u8,
    pub root_zobrist_hex: String,
    pub root_stones: Vec<RootStone>,
    #[serde(default)]
    pub root_actions: Vec<Action>,
    pub attacker: Color,
    pub to_move: Color,
    pub search_kind: SearchKind,
    pub status: ProofStatus,
    pub dag: ProofDag,
    pub nodes_explored: u64,
    pub elapsed_ms: u64,
    pub sha256_digest: String,
}

impl ProofCertificate {
    /// Computes the canonical SHA-256 over the certificate body (with `sha256_digest` cleared).
    pub fn compute_sha256(&self) -> String {
        let mut copy = self.clone();
        copy.sha256_digest.clear();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn finalize_hash(mut self) -> Self {
        self.sha256_digest = self.compute_sha256();
        self
    }
}
