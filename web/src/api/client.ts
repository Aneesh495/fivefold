import type {
  Action,
  ApiErrorPayload,
  BoardAnalysisResponse,
  CalibrationResponse,
  CellExplanation,
  Color,
  Coord,
  EngineEvalKind,
  FivefoldRecord,
  GameAuditLogResponse,
  GameSnapshot,
  GameVariationResponse,
  HealthResponse,
  LiveBoardCompareResponse,
  MultiPvResponse,
  OpeningAtlasEntry,
  OpeningBookEntry,
  PracticePuzzle,
  QuickMatchResponse,
  RenjuCurriculumCase,
  ReplayResponse,
  RifOpeningEntry,
  RuleCounterexampleCase,
  RuleProfile,
  Seat,
  ServerTelemetrySnapshot,
  SessionMode,
  SgfAndTrapsResponse,
  SpatialAndHeatmapResponse,
  SwapAdvisorResponse,
  SwissTournamentReport,
} from '../types/api';

export class ApiRequestError extends Error {
  code: string;
  explanation?: CellExplanation | null;

  constructor(payload: ApiErrorPayload) {
    super(payload.error);
    this.code = payload.code;
    this.explanation = payload.explanation;
  }
}

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(url, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  });
  const text = await resp.text();
  let data;
  try {
    data = text ? JSON.parse(text) : null;
  } catch (error) {
    if (!resp.ok) {
      throw new Error(`HTTP ${resp.status}: ${text}`);
    }
    throw error;
  }
  if (!resp.ok) {
    if (data && typeof data === 'object' && 'error' in data) {
      throw new ApiRequestError(data as ApiErrorPayload);
    }
    throw new Error(`HTTP ${resp.status}: ${text}`);
  }
  return data as T;
}

export const fivefoldApi = {
  health: () => requestJson<HealthResponse>('/api/health'),
  profiles: () => requestJson<RuleProfile[]>('/api/profiles'),
  puzzles: () => requestJson<PracticePuzzle[]>('/api/puzzles'),
  samples: () => requestJson<FivefoldRecord[]>('/api/samples'),

  createGame: (params: {
    profile_slug: string;
    mode: SessionMode;
    human_seat: Seat;
    time_budget_ms: number;
    seat1_eval: EngineEvalKind;
    seat2_eval: EngineEvalKind;
    puzzle_id?: string;
  }) =>
    requestJson<GameSnapshot>('/api/games', {
      method: 'POST',
      body: JSON.stringify(params),
    }),

  getGame: (id: string) => requestJson<GameSnapshot>(`/api/games/${id}`),

  applyAction: (id: string, action: Action) =>
    requestJson<GameSnapshot>(`/api/games/${id}/action`, {
      method: 'POST',
      body: JSON.stringify({ action }),
    }),

  botMove: (id: string, params?: { time_budget_ms?: number; eval_kind?: EngineEvalKind }, signal?: AbortSignal) =>
    requestJson<GameSnapshot>(`/api/games/${id}/bot-move`, {
      method: 'POST',
      body: JSON.stringify(params ?? {}),
      signal,
    }),

  undo: (id: string) =>
    requestJson<GameSnapshot>(`/api/games/${id}/undo`, {
      method: 'POST',
    }),

  cancel: (id: string) =>
    requestJson<GameSnapshot>(`/api/games/${id}/cancel`, {
      method: 'POST',
    }),

  explain: (id: string, coord: Coord) =>
    requestJson<CellExplanation>(`/api/games/${id}/explain`, {
      method: 'POST',
      body: JSON.stringify({ coord }),
    }),

  analyze: (
    id: string,
    params: { attacker?: Color; run_vcf?: boolean; run_vct?: boolean; run_dfpn?: boolean; time_budget_ms?: number },
    signal?: AbortSignal,
  ) =>
    requestJson<BoardAnalysisResponse>(`/api/games/${id}/analyze`, {
      method: 'POST',
      body: JSON.stringify(params),
      signal,
    }),

  exportRecord: (id: string) => requestJson<FivefoldRecord>(`/api/games/${id}/export`),

  compareProfiles: (id: string) =>
    requestJson<LiveBoardCompareResponse>(`/api/games/${id}/compare-profiles`),

  swapEval: (id: string) => requestJson<SwapAdvisorResponse>(`/api/games/${id}/swap-eval`),

  counterexamples: () => requestJson<RuleCounterexampleCase[]>('/api/counterexamples'),

  rif26Openings: () => requestJson<RifOpeningEntry[]>('/api/openings/rif26'),

  openingBook: () => requestJson<OpeningBookEntry[]>('/api/openings/book'),

  openingAtlas: () => requestJson<OpeningAtlasEntry[]>('/api/openings/atlas'),

  multiPv: (id: string) => requestJson<MultiPvResponse>(`/api/games/${id}/multi-pv`),

  fromFen: (fen: string, mode?: SessionMode) =>
    requestJson<GameSnapshot>('/api/games/from-fen', {
      method: 'POST',
      body: JSON.stringify({ fen, mode }),
    }),

  importRecord: (params: { format: string; content: string; profile_slug?: string }) =>
    requestJson<ReplayResponse>('/api/records/import', {
      method: 'POST',
      body: JSON.stringify(params),
    }),

  quickMatch: (params?: { games?: number; max_plies?: number; seed?: number }) =>
    requestJson<QuickMatchResponse>('/api/arena/quick-match', {
      method: 'POST',
      body: JSON.stringify(params ?? {}),
    }),

  calibration: () => requestJson<CalibrationResponse>('/api/calibration'),

  gameVariations: (id: string) =>
    requestJson<GameVariationResponse>(`/api/games/${id}/variations`),

  gameAuditLog: (id: string, max_depth?: number) =>
    requestJson<GameAuditLogResponse>(`/api/games/${id}/audit-log`, {
      method: 'POST',
      body: JSON.stringify({ max_depth }),
    }),

  renjuCurriculum: () => requestJson<RenjuCurriculumCase[]>('/api/renju/curriculum'),

  loadCurriculumCase: (case_id: string) =>
    requestJson<GameSnapshot>('/api/renju/curriculum/load', {
      method: 'POST',
      body: JSON.stringify({ case_id }),
    }),

  spatialHeatmap: (id: string) =>
    requestJson<SpatialAndHeatmapResponse>(`/api/games/${id}/spatial-heatmap`),

  sgfAndTraps: (id: string) =>
    requestJson<SgfAndTrapsResponse>(`/api/games/${id}/sgf-export`),

  swissTournament: (params?: { profile_slug?: string; rounds?: number }) =>
    requestJson<SwissTournamentReport>('/api/arena/swiss', {
      method: 'POST',
      body: JSON.stringify(params ?? {}),
    }),

  serverMetrics: () => requestJson<ServerTelemetrySnapshot>('/api/metrics/server'),
};
