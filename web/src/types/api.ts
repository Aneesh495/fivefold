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

export interface LiveBoardCompareResponse {
  profile_slug: string;
  divergence: {
    freestyle_winning_moves: Coord[];
    exact5_non_winning_overlines: Coord[];
    renju_forbidden_moves: Coord[];
    renju_apparent_3x3_legal_moves: Coord[];
  };
  renju_audit: {
    board_size: number;
    total_empty: number;
    legal_moves: number;
    winning_fives: Coord[];
    win_precedence_overrides: Coord[];
    overlines: Coord[];
    double_fours: Coord[];
    real_double_threes: Coord[];
    apparent_only_double_threes: Coord[];
  };
  window_stats: {
    total_five_windows: number;
    black_live_windows: number;
    white_live_windows: number;
    dead_windows: number;
    empty_windows: number;
    black_max_fill: number;
    white_max_fill: number;
  };
  shape_metrics: {
    own_bridges: number;
    opp_bridges: number;
    own_live_window_potential: number;
    opp_live_window_potential: number;
    black_forbidden_pressure_count: number;
    shape_cp: number;
  };
  rif_opening_match: {
    entry: {
      code: string;
      name: string;
      japanese_name: string;
      family: 'direct' | 'indirect';
      balance_note: string;
    };
    matched_symmetry: string;
  } | null;
  compact_fen: string;
  algebraic_history: string;
}

export interface RuleCounterexampleCase {
  case_id: string;
  title: string;
  summary: string;
  attacker: Color;
  stones: Array<[Coord, Color]>;
  freestyle_status: ProofStatus;
  exact5_status: ProofStatus;
  renju_status: ProofStatus;
}

export interface RifOpeningEntry {
  code: string;
  name: string;
  japanese_name: string;
  family: 'direct' | 'indirect';
  move1: Coord;
  move2: Coord;
  move3: Coord;
  balance_note: string;
}

export interface SwapAdvisorResponse {
  swap_report: {
    white_score_cp: number;
    black_score_cp: number;
    recommended_decision: SwapDecision;
    rationale: string;
  } | null;
  soosyrv_proposals: Array<{
    coord: Coord;
    algebraic: string;
    score_for_black_cp: number;
    canonical_key_prefix: string;
  }>;
}

export interface MultiPvLine {
  rank: number;
  root_move: Coord;
  algebraic: string;
  score_cp: number;
  depth: number;
  nodes_explored: number;
  continuation_algebraic: string[];
  continuation_coords: Coord[];
}

export interface DefenseRefutationEntry {
  defense: Coord;
  algebraic: string;
  survives_vcf: boolean;
  attacker_refutation_move: Coord | null;
}

export interface DetectedMotif {
  coord: Coord;
  algebraic: string;
  color: Color;
  kind: string;
  description: string;
}

export interface OpeningBookEntry {
  id: string;
  profile_id: string;
  name: string;
  moves: Coord[];
  expected_balance: string;
  notes: string;
}

export interface MultiPvResponse {
  to_move: Color;
  lines: MultiPvLine[];
  refutations: DefenseRefutationEntry[];
  motifs: DetectedMotif[];
  book_match: OpeningBookEntry | null;
}

export interface ProfileArenaStats {
  profile_slug: string;
  games: number;
  learned_wins: number;
  draws: number;
  classical_wins: number;
  timeouts: number;
  avg_plies: number;
}

export interface EloComparisonReport {
  profile_slug: string;
  total_games: number;
  learned_wins: number;
  classical_wins: number;
  draws: number;
  learned_score_rate: number;
  elo_diff_learned_minus_classical: number;
  elo_95ci_halfwidth: number;
}

export interface QuickMatchResponse {
  elapsed_ms: number;
  summary: {
    games_attempted: number;
    games_completed: number;
    illegal_moves_observed: number;
    timeouts_observed: number;
    per_profile: ProfileArenaStats[];
  };
  rollup: {
    elo_rows: EloComparisonReport[];
    per_profile_markdown: string;
    csv_table: string;
  };
}

export interface CalibrationResponse {
  model_id: string;
  weights_sha256: string;
  calibration: {
    sample_count: number;
    expected_calibration_error: number;
    learned_brier_score: number;
    classical_brier_score: number;
    bins: Array<{
      bucket_min: number;
      bucket_max: number;
      count: number;
      mean_pred: number;
      mean_target: number;
    }>;
  };
  ablation: {
    holdout_samples: number;
    takeaway: string;
  };
}

export interface GameVariationResponse {
  session_id: string;
  ply_count: number;
  tape_integrity_ok: boolean;
  compact_fen: string;
  sgf: string;
  ascii_board: string;
  threat_matrix: {
    top_intersections: Array<{
      coord: Coord;
      algebraic: string;
      black_score: number;
      white_score: number;
      dual_purpose_weight: number;
    }>;
  };
}

export interface GameAuditLogResponse {
  session_id: string;
  dependency_roots_evaluated: number;
  trace_steps: Array<{
    depth: number;
    node_id: number;
    attacker_move: Coord;
    attacker_algebraic: string;
    category: string;
  }>;
  report: {
    status_label: string;
    total_dag_nodes: number;
    max_depth: number;
    sha256_valid: boolean;
    markdown_summary: string;
  };
}

export interface RenjuCurriculumCase {
  id: string;
  title: string;
  stones: Array<[Coord, Color]>;
  probe: Coord;
  expected_black_legal: boolean;
  expected_foul: string | null;
  expected_exact_five_win: boolean;
  expected_win_precedence_override: boolean;
  rule_citation: string;
}

export interface SpatialAndHeatmapResponse {
  session_id: string;
  to_move: Color;
  spatial: {
    black_clusters: unknown[];
    white_clusters: unknown[];
    black_frontier: Coord[];
    white_frontier: Coord[];
    net_territorial_balance: number;
  };
  heatmap: {
    hot_squares: Array<{
      coord: Coord;
      algebraic: string;
      black_potential: number;
      white_potential: number;
      black_forbidden: boolean;
    }>;
  };
  eval_v2: {
    score_for_to_move_cp: number;
    connectivity_bridge_cp: number;
    own_fork_threats: number;
    opp_fork_threats: number;
  };
  puct: {
    best_move: Coord | null;
    total_simulations: number;
    children: Array<{
      coord: Coord;
      algebraic: string;
      visits: number;
      mean_value: number;
      prior: number;
    }>;
  };
  defense_suite: {
    surviving_moves: Coord[];
    entries: unknown[];
  };
  gomocup_suggested_wire: string;
}

export interface SgfAndTrapsResponse {
  session_id: string;
  export: {
    profile_slug: string;
    profile_version: string;
    sgf_text: string;
    markdown_table: string;
    total_plies: number;
    swap_occurred: boolean;
  };
  swap_traps: {
    profile_slug: string;
    phase_label: string;
    black_has_forced_vcf: boolean;
    black_has_forced_vct: boolean;
    white_has_forced_vcf: boolean;
    key_trap_move: Coord | null;
    recommended_swap: SwapDecision;
    explanation: string;
  };
}

export interface SwissTournamentReport {
  profile_slug: string;
  rounds: number;
  games_played: number;
  standings: Array<{
    rank: number;
    competitor_id: string;
    display_name: string;
    points_x2: number;
    wins: number;
    draws: number;
    losses: number;
    buchholz_x2: number;
    sonneborn_berger_x4: number;
  }>;
}

export interface ServerTelemetrySnapshot {
  active_sessions: number;
  total_plies_across_sessions: number;
  finished_sessions: number;
  session_wdl: SessionWdl;
  loaded_model_id: string;
  loaded_model_sha256: string;
  profiles_registered: number;
}

export interface OpeningAtlasEntry {
  atlas_id: string;
  title: string;
  protocol: 'free' | 'swap2' | 'soosyrv8';
  profile_id: string;
  initial_moves: Coord[];
  sharp_tactical_index: number;
  historical_context: string;
  key_swap_principle: string;
}
