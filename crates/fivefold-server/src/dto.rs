use serde::{Deserialize, Serialize};

use fivefold_core::{
    Action, CellExplanation, Color, Coord, FivefoldRecord, GameOutcome, OpeningPhase, RuleProfile,
    Seat,
};
use fivefold_eval::EvalBreakdown;
use fivefold_search::EngineAdvice;
use fivefold_threat::{ProofCertificate, ThreatAnalysis};
use fivefold_verify::ProofVerificationResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    HumanVsBot,
    HumanVsHuman,
    EngineVsEngine,
    Practice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineEvalKind {
    Classical,
    Learned,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateGameRequest {
    pub profile_slug: String,
    pub mode: SessionMode,
    #[serde(default = "default_seat")]
    pub human_seat: Seat,
    #[serde(default = "default_budget_ms")]
    pub time_budget_ms: u64,
    #[serde(default = "default_eval_kind")]
    pub seat1_eval: EngineEvalKind,
    #[serde(default = "default_eval_kind")]
    pub seat2_eval: EngineEvalKind,
    pub puzzle_id: Option<String>,
}

fn default_seat() -> Seat {
    Seat::PlayerOne
}
fn default_budget_ms() -> u64 {
    600
}
fn default_eval_kind() -> EngineEvalKind {
    EngineEvalKind::Classical
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApplyActionRequest {
    pub action: Action,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BotMoveRequest {
    pub time_budget_ms: Option<u64>,
    pub eval_kind: Option<EngineEvalKind>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExplainSquareRequest {
    pub coord: Coord,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyzeRequest {
    pub attacker: Option<Color>,
    pub run_vcf: Option<bool>,
    pub run_vct: Option<bool>,
    pub run_dfpn: Option<bool>,
    pub time_budget_ms: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportRecordRequest {
    pub format: String, // "json", "sgf", "psq"
    pub content: String,
    pub profile_slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoneCellView {
    pub row: u8,
    pub col: u8,
    pub algebraic: String,
    pub color: Option<Color>,
    pub forbidden_for_black: bool,
    pub foul_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItemView {
    pub ply: usize,
    pub acting_seat: Seat,
    pub placed_color: Option<Color>,
    pub label: String,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionWdl {
    pub player_one_wins: usize,
    pub player_two_wins: usize,
    pub draws: usize,
    pub black_wins: usize,
    pub white_wins: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSnapshot {
    pub session_id: String,
    pub mode: SessionMode,
    pub human_seat: Seat,
    pub time_budget_ms: u64,
    pub seat1_eval: EngineEvalKind,
    pub seat2_eval: EngineEvalKind,
    pub profile: RuleProfile,
    pub phase: OpeningPhase,
    pub phase_label: String,
    pub black_seat: Seat,
    pub white_seat: Seat,
    pub active_seat: Seat,
    pub to_move_color: Option<Color>,
    pub root_zobrist_hex: String,
    pub state_zobrist_hex: String,
    pub board_size: u8,
    pub stone_count: usize,
    pub cells: Vec<StoneCellView>,
    pub last_move: Option<Coord>,
    pub proposed_fifth_moves: Vec<Coord>,
    pub outcome: Option<GameOutcome>,
    pub history: Vec<HistoryItemView>,
    pub classical_eval: Option<EvalBreakdown>,
    pub last_advice: Option<EngineAdvice>,
    pub session_wdl: SessionWdl,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardAnalysisResponse {
    pub state_zobrist_hex: String,
    pub attacker: Color,
    pub threat_analysis: ThreatAnalysis,
    pub vcf_certificate: Option<ProofCertificate>,
    pub vcf_verification: Option<ProofVerificationResult>,
    pub vct_certificate: Option<ProofCertificate>,
    pub vct_verification: Option<ProofVerificationResult>,
    pub dfpn_certificate: Option<ProofCertificate>,
    pub dfpn_verification: Option<ProofVerificationResult>,
    pub advice: Option<EngineAdvice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PracticePuzzle {
    pub puzzle_id: String,
    pub title: String,
    pub category: String,
    pub profile_slug: String,
    pub profile_version: String,
    pub description: String,
    pub to_move: Color,
    pub stones: Vec<(Coord, Color)>,
    pub expected_best_moves: Vec<Coord>,
    pub forbidden_trap_squares: Vec<Coord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayResponse {
    pub record: FivefoldRecord,
    pub root_zobrist_hex: String,
    pub final_zobrist_hex: String,
    pub steps: Vec<ReplayStepView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayStepView {
    pub ply: usize,
    pub label: String,
    pub phase_label: String,
    pub black_seat: Seat,
    pub white_seat: Seat,
    pub active_seat: Seat,
    pub to_move_color: Option<Color>,
    pub zobrist_hex: String,
    pub cells: Vec<Option<Color>>,
    pub last_move: Option<Coord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub model_id: String,
    pub model_sha256: String,
    pub profiles_count: usize,
    pub puzzles_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
    pub code: String,
    pub explanation: Option<CellExplanation>,
}
