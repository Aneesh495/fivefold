export type Color = 'black' | 'white';
export type Seat = 'player_one' | 'player_two';
export type SessionMode = 'human_vs_bot' | 'human_vs_human' | 'engine_vs_engine' | 'practice';
export type EngineEvalKind = 'classical' | 'learned';
export type SwapDecision = 'take_black' | 'take_white' | 'place_two_more';

export interface Coord {
  row: number;
  col: number;
}

export interface RuleProfile {
  id: string;
  slug: string;
  display_name: string;
  version: string;
  board_size: number;
  win_rule_black: 'five_or_more' | 'exactly_five';
  win_rule_white: 'five_or_more' | 'exactly_five';
  black_forbidden: 'none' | 'renju_rif';
  white_forbidden: 'none' | 'renju_rif';
  opening_protocol: 'free' | 'swap2' | 'soosyrv8';
  symmetric_rules: boolean;
  tournament_claim_mapping: string;
  policy_limits: string[];
}

export type GameOutcome =
  | {
      kind: 'win';
      winner_color: Color;
      winner_seat: Seat;
      reason: unknown;
      winning_line: Coord[];
    }
  | {
      kind: 'draw';
      reason: string;
    };

export type OpeningPhase =
  | { phase: 'swap2_place1' }
  | { phase: 'swap2_place2' }
  | { phase: 'swap2_place3' }
  | { phase: 'swap2_first_choice' }
  | { phase: 'swap2_place4' }
  | { phase: 'swap2_place5' }
  | { phase: 'swap2_second_choice' }
  | { phase: 'soosyrv_move1_center' }
  | { phase: 'soosyrv_move2' }
  | { phase: 'soosyrv_move3' }
  | { phase: 'soosyrv_swap1' }
  | { phase: 'soosyrv_move4' }
  | { phase: 'soosyrv_swap2' }
  | { phase: 'soosyrv_propose5' }
  | { phase: 'soosyrv_choose5' }
  | { phase: 'normal_play' }
  | { phase: 'finished' } & GameOutcome;

export type Action =
  | { type: 'place_stone'; coord: Coord }
  | { type: 'swap_choice'; decision: SwapDecision }
  | { type: 'propose_fifth_moves'; candidates: Coord[] }
  | { type: 'select_fifth_move'; coord: Coord }
  | { type: 'resign'; seat: Seat };

export interface StoneCellView {
  row: number;
  col: number;
  algebraic: string;
  color: Color | null;
  forbidden_for_black: boolean;
  foul_label: string | null;
}

export interface HistoryItemView {
  ply: number;
  acting_seat: Seat;
  placed_color: Color | null;
  label: string;
  action: Action;
}

export interface SessionWdl {
  player_one_wins: number;
  player_two_wins: number;
  draws: number;
  black_wins: number;
  white_wins: number;
}

export interface EvalBreakdown {
  total_cp: number;
  own_pattern_cp: number;
  opp_pattern_cp: number;
  tempo_cp: number;
  synergy_cp: number;
  positional_cp: number;
  immediate_wins: number;
  opp_immediate_wins: number;
}

export type ProofStatus =
  | {
      status: 'proved_win';
      winner: Color;
      depth_bound: number;
      winning_move: Coord | null;
    }
  | {
      status: 'proved_loss';
      loser: Color;
      depth_bound: number;
    }
  | { status: 'proved_draw' }
  | {
      status: 'unresolved';
      reason: string;
      nodes_explored: number;
      best_heuristic_move: Coord | null;
    };

export interface ProofEdge {
  move_played: Coord;
  child_id: number;
  threat_category: string | null;
  opponent_counterwin_checked: boolean;
}

export interface ProofDagNode {
  id: number;
  zobrist_hex: string;
  to_move: Color;
  node_kind: 'or_node' | 'and_node' | 'terminal_win' | 'terminal_loss' | 'terminal_draw' | 'lemma_leaf';
  reduction_lemma: string;
  selected_move: Coord | null;
  children: ProofEdge[];
  proof_number: number;
  disproof_number: number;
}

export interface ProofCertificate {
  schema_version: string;
  certificate_id: string;
  profile_slug: string;
  profile_version: string;
  opening_phase: string;
  board_size: number;
  root_zobrist_hex: string;
  attacker: Color;
  to_move: Color;
  search_kind: string;
  status: ProofStatus;
  dag: {
    root_id: number;
    nodes: ProofDagNode[];
  };
  nodes_explored: number;
  elapsed_ms: number;
  sha256_digest: string;
}

export interface ProofVerificationResult {
  certificate_id: string;
  passed: boolean;
  failure_kind: string | null;
  detail: string;
  nodes_checked: number;
  edges_checked: number;
}

export interface EngineAdvice {
  profile_slug: string;
  profile_version: string;
  root_zobrist_hex: string;
  phase: OpeningPhase;
  recommended_action: Action;
  certainty: 'certified_proof' | 'heuristic_bounded_search' | 'opening_protocol_decision';
  score_cp: number;
  completed_depth: number;
  nodes_explored: number;
  elapsed_ms: number;
  timed_out: boolean;
  summary: string;
  proof_certificate: ProofCertificate | null;
  top_candidates: Array<{
    coord: Coord;
    algebraic: string;
    score_cp: number;
  }>;
}

export interface GameSnapshot {
  session_id: string;
  mode: SessionMode;
  human_seat: Seat;
  time_budget_ms: number;
  seat1_eval: EngineEvalKind;
  seat2_eval: EngineEvalKind;
  profile: RuleProfile;
  phase: OpeningPhase;
  phase_label: string;
  black_seat: Seat;
  white_seat: Seat;
  active_seat: Seat;
  to_move_color: Color | null;
  root_zobrist_hex: string;
  state_zobrist_hex: string;
  board_size: number;
  stone_count: number;
  cells: StoneCellView[];
  last_move: Coord | null;
  proposed_fifth_moves: Coord[];
  outcome: GameOutcome | null;
  history: HistoryItemView[];
  classical_eval: EvalBreakdown | null;
  last_advice: EngineAdvice | null;
  session_wdl: SessionWdl;
  cancelled: boolean;
}

export interface ThreatInstance {
  attacker: Color;
  category: string;
  gain_square: Coord;
  cost_squares: Coord[];
  rest_squares: Coord[];
  threat_axes: string[];
  tempo_priority: number;
}

export interface OverlappingDefense {
  coord: Coord;
  threats_blocked: number;
  creates_counter_four: boolean;
  creates_counter_five: boolean;
  is_legal_for_defender: boolean;
}

export interface ThreatAnalysis {
  attacker: Color;
  defender: Color;
  attacker_threats: ThreatInstance[];
  defender_immediate_fives: Coord[];
  defender_fours: Coord[];
  defender_open_threes: Coord[];
  overlapping_defenses: OverlappingDefense[];
}

export interface BoardAnalysisResponse {
  state_zobrist_hex: string;
  attacker: Color;
  threat_analysis: ThreatAnalysis;
  vcf_certificate: ProofCertificate | null;
  vcf_verification: ProofVerificationResult | null;
  vct_certificate: ProofCertificate | null;
  vct_verification: ProofVerificationResult | null;
  dfpn_certificate: ProofCertificate | null;
  dfpn_verification: ProofVerificationResult | null;
  advice: EngineAdvice | null;
}

export interface CellExplanation {
  coord: Coord;
  algebraic: string;
  is_legal: boolean;
  status_code: string;
  headline: string;
  details: string[];
  foul: string | null;
  apparent_only_three: boolean;
  win_precedence_override: boolean;
  witness_coords: Coord[];
}

export interface PracticePuzzle {
  puzzle_id: string;
  title: string;
  category: string;
  profile_slug: string;
  profile_version: string;
  description: string;
  to_move: Color;
  stones: Array<[Coord, Color]>;
  expected_best_moves: Coord[];
  forbidden_trap_squares: Coord[];
}

export interface ReplayStepView {
  ply: number;
  label: string;
  phase_label: string;
  black_seat: Seat;
  white_seat: Seat;
  active_seat: Seat;
  to_move_color: Color | null;
  zobrist_hex: string;
  cells: Array<Color | null>;
  last_move: Coord | null;
}

export interface FivefoldRecord {
  schema_version: string;
  record_id: string;
  profile_slug: string;
  profile_version: string;
  opening_phase: string;
  board_size: number;
  actions: Action[];
  source_note: string;
}

export interface ReplayResponse {
  record: FivefoldRecord;
  root_zobrist_hex: string;
  final_zobrist_hex: string;
  steps: ReplayStepView[];
}

export interface HealthResponse {
  status: string;
  version: string;
  model_id: string;
  model_sha256: string;
  profiles_count: number;
  puzzles_count: number;
}

export interface ApiErrorPayload {
  error: string;
  code: string;
  explanation?: CellExplanation | null;
}
