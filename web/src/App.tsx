import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ApiRequestError, fivefoldApi } from './api/client';
import { ArenaStatsPanel } from './components/ArenaStatsPanel';
import { BoardGeometryPanel } from './components/BoardGeometryPanel';
import { BoardGrid, type BoardOverlayMarkers } from './components/BoardGrid';
import { EvaluationTelemetryPanel } from './components/EvaluationTelemetryPanel';
import { KeyboardHelpModal } from './components/KeyboardHelpModal';
import { MatchTelemetryCharts } from './components/MatchTelemetryCharts';
import { MultiPvExplorer } from './components/MultiPvExplorer';
import { OpeningAtlasPanel } from './components/OpeningAtlasPanel';
import { OpeningWizard } from './components/OpeningWizard';
import { PracticePanel } from './components/PracticePanel';
import { ProfileComparisonPanel } from './components/ProfileComparisonPanel';
import { RenjuCurriculumPanel } from './components/RenjuCurriculumPanel';
import { ReplayPanel } from './components/ReplayPanel';
import { RifCatalogPanel } from './components/RifCatalogPanel';
import { SgfAnnotationPanel } from './components/SgfAnnotationPanel';
import { SwissStandingsPanel } from './components/SwissStandingsPanel';
import { ThreatHeatmapPanel } from './components/ThreatHeatmapPanel';
import { ThreatProofPanel } from './components/ThreatProofPanel';
import { TrainingMetricsPanel } from './components/TrainingMetricsPanel';
import { VariationTreePanel } from './components/VariationTreePanel';
import type {
  Action,
  BoardAnalysisResponse,
  CalibrationResponse,
  CellExplanation,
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
  StoneCellView,
  SwapAdvisorResponse,
  SwissTournamentReport,
  ThreatInstance,
} from './types/api';

type WorkspaceTab = 'play' | 'practice' | 'replay' | 'compare' | 'policies';

export const App: React.FC = () => {
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [profiles, setProfiles] = useState<RuleProfile[]>([]);
  const [puzzles, setPuzzles] = useState<PracticePuzzle[]>([]);
  const [samples, setSamples] = useState<FivefoldRecord[]>([]);

  const [selectedProfile, setSelectedProfile] = useState<string>('standard-swap2');
  const [selectedMode, setSelectedMode] = useState<SessionMode>('human_vs_bot');
  const [humanSeat, setHumanSeat] = useState<Seat>('player_one');
  const [timeBudgetMs, setTimeBudgetMs] = useState<number>(400);
  const [seat1Eval, setSeat1Eval] = useState<EngineEvalKind>('classical');
  const [seat2Eval, setSeat2Eval] = useState<EngineEvalKind>('learned');

  const [snapshot, setSnapshot] = useState<GameSnapshot | null>(null);
  const [activeTab, setActiveTab] = useState<WorkspaceTab>('play');
  const [cursor, setCursor] = useState<Coord>({ row: 7, col: 7 });
  const [inspectMode, setInspectMode] = useState<boolean>(false);
  const [draftFifth, setDraftFifth] = useState<Coord[]>([]);
  const [explanation, setExplanation] = useState<CellExplanation | null>(null);
  const [analysis, setAnalysis] = useState<BoardAnalysisResponse | null>(null);
  const [highlightedThreat, setHighlightedThreat] = useState<ThreatInstance | null>(null);
  const [activePuzzle, setActivePuzzle] = useState<PracticePuzzle | null>(null);

  const [activeReplay, setActiveReplay] = useState<ReplayResponse | null>(null);
  const [replayPly, setReplayPly] = useState<number>(0);
  const [importError, setImportError] = useState<string | null>(null);
  const [counterexamples, setCounterexamples] = useState<RuleCounterexampleCase[]>([]);
  const [liveCompare, setLiveCompare] = useState<LiveBoardCompareResponse | null>(null);
  const [swapAdvisor, setSwapAdvisor] = useState<SwapAdvisorResponse | null>(null);
  const [multiPvData, setMultiPvData] = useState<MultiPvResponse | null>(null);
  const [openingBook, setOpeningBook] = useState<OpeningBookEntry[]>([]);
  const [quickMatch, setQuickMatch] = useState<QuickMatchResponse | null>(null);
  const [runningQuickMatch, setRunningQuickMatch] = useState<boolean>(false);
  const [calibration, setCalibration] = useState<CalibrationResponse | null>(null);
  const [loadingCalib, setLoadingCalib] = useState<boolean>(false);
  const [variations, setVariations] = useState<GameVariationResponse | null>(null);
  const [loadingVariations, setLoadingVariations] = useState<boolean>(false);
  const [auditLog, setAuditLog] = useState<GameAuditLogResponse | null>(null);
  const [loadingAuditLog, setLoadingAuditLog] = useState<boolean>(false);
  const [rifOpenings, setRifOpenings] = useState<RifOpeningEntry[]>([]);
  const [openingAtlas, setOpeningAtlas] = useState<OpeningAtlasEntry[]>([]);
  const [renjuCurriculum, setRenjuCurriculum] = useState<RenjuCurriculumCase[]>([]);
  const [spatialHeatmap, setSpatialHeatmap] = useState<SpatialAndHeatmapResponse | null>(null);
  const [loadingHeatmap, setLoadingHeatmap] = useState<boolean>(false);
  const [sgfTraps, setSgfTraps] = useState<SgfAndTrapsResponse | null>(null);
  const [loadingSgfTraps, setLoadingSgfTraps] = useState<boolean>(false);
  const [swissReport, setSwissReport] = useState<SwissTournamentReport | null>(null);
  const [runningSwiss, setRunningSwiss] = useState<boolean>(false);
  const [serverTelemetry, setServerTelemetry] = useState<ServerTelemetrySnapshot | null>(null);
  const [helpOpen, setHelpOpen] = useState<boolean>(false);
  const [fenError, setFenError] = useState<string | null>(null);

  const [busyBot, setBusyBot] = useState<boolean>(false);
  const [analyzing, setAnalyzing] = useState<boolean>(false);
  const [autoEngineRun, setAutoEngineRun] = useState<boolean>(false);
  const [bannerError, setBannerError] = useState<string | null>(null);

  const botAbortRef = useRef<AbortController | null>(null);
  const analyzeAbortRef = useRef<AbortController | null>(null);

  const startNewGame = useCallback(
    async (overrides?: {
      profileSlug?: string;
      mode?: SessionMode;
      humanSeat?: Seat;
      puzzle?: PracticePuzzle | null;
    }) => {
      botAbortRef.current?.abort();
      analyzeAbortRef.current?.abort();
      setAutoEngineRun(false);
      setBannerError(null);
      setExplanation(null);
      setAnalysis(null);
      setHighlightedThreat(null);
      setDraftFifth([]);

      const prof = overrides?.profileSlug ?? selectedProfile;
      const md = overrides?.mode ?? selectedMode;
      const hseat = overrides?.humanSeat ?? humanSeat;
      const pz = overrides?.puzzle;

      try {
        const snap = await fivefoldApi.createGame({
          profile_slug: prof,
          mode: md,
          human_seat: hseat,
          time_budget_ms: timeBudgetMs,
          seat1_eval: seat1Eval,
          seat2_eval: seat2Eval,
          puzzle_id: pz?.puzzle_id,
        });
        setSnapshot(snap);
        setActivePuzzle(pz ?? null);
        const mid = Math.floor(snap.board_size / 2);
        setCursor({ row: mid, col: mid });
        window.sessionStorage.setItem('fivefold_session_id', snap.session_id);
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    },
    [humanSeat, seat1Eval, seat2Eval, selectedMode, selectedProfile, timeBudgetMs],
  );

  useEffect(() => {
    (async () => {
      try {
        const [h, profs, pzs, smps, cxs, book, rifs, curr, atlas] = await Promise.all([
          fivefoldApi.health(),
          fivefoldApi.profiles(),
          fivefoldApi.puzzles(),
          fivefoldApi.samples(),
          fivefoldApi.counterexamples(),
          fivefoldApi.openingBook(),
          fivefoldApi.rif26Openings(),
          fivefoldApi.renjuCurriculum(),
          fivefoldApi.openingAtlas(),
        ]);
        setHealth(h);
        setProfiles(profs);
        setPuzzles(pzs);
        setSamples(smps);
        setCounterexamples(cxs);
        setOpeningBook(book);
        setRifOpenings(rifs);
        setRenjuCurriculum(curr);
        setOpeningAtlas(atlas);

        const savedId = window.sessionStorage.getItem('fivefold_session_id');
        if (savedId) {
          try {
            const existing = await fivefoldApi.getGame(savedId);
            setSnapshot(existing);
            setSelectedProfile(existing.profile.slug);
            setSelectedMode(existing.mode);
            return;
          } catch {
            // Session expired across server restart; create a fresh default game.
          }
        }
        const initial = await fivefoldApi.createGame({
          profile_slug: 'standard-swap2',
          mode: 'human_vs_bot',
          human_seat: 'player_one',
          time_budget_ms: 400,
          seat1_eval: 'classical',
          seat2_eval: 'learned',
        });
        setSnapshot(initial);
        window.sessionStorage.setItem('fivefold_session_id', initial.session_id);
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    })();
  }, []);

  const handleAction = useCallback(
    async (action: Action) => {
      if (!snapshot) return;
      setBannerError(null);
      try {
        const updated = await fivefoldApi.applyAction(snapshot.session_id, action);
        setSnapshot(updated);
        setDraftFifth([]);
        setAnalysis(null);
        setHighlightedThreat(null);
        if (action.type === 'place_stone') {
          const expl = await fivefoldApi.explain(snapshot.session_id, action.coord);
          setExplanation(expl);
        }
      } catch (err) {
        if (err instanceof ApiRequestError) {
          setBannerError(err.message);
          if (err.explanation) {
            setExplanation(err.explanation);
          }
        } else {
          setBannerError(err instanceof Error ? err.message : String(err));
        }
      }
    },
    [snapshot],
  );

  const handleBotMove = useCallback(async () => {
    if (!snapshot || snapshot.outcome || busyBot) return;
    setBannerError(null);
    setBusyBot(true);
    const ac = new AbortController();
    botAbortRef.current = ac;
    try {
      const updated = await fivefoldApi.botMove(
        snapshot.session_id,
        { time_budget_ms: timeBudgetMs },
        ac.signal,
      );
      setSnapshot(updated);
      setAnalysis(null);
      setHighlightedThreat(null);
    } catch (err) {
      if ((err as Error).name !== 'AbortError') {
        setBannerError(err instanceof Error ? err.message : String(err));
        setAutoEngineRun(false);
      }
    } finally {
      setBusyBot(false);
    }
  }, [busyBot, snapshot, timeBudgetMs]);

  const handleUndo = useCallback(async () => {
    if (!snapshot) return;
    setBannerError(null);
    setAutoEngineRun(false);
    try {
      const updated = await fivefoldApi.undo(snapshot.session_id);
      setSnapshot(updated);
      setAnalysis(null);
      setHighlightedThreat(null);
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [snapshot]);

  const handleCancel = useCallback(async () => {
    botAbortRef.current?.abort();
    analyzeAbortRef.current?.abort();
    setAutoEngineRun(false);
    setBusyBot(false);
    setAnalyzing(false);
    if (snapshot) {
      try {
        const updated = await fivefoldApi.cancel(snapshot.session_id);
        setSnapshot(updated);
      } catch {
        // Ignore network errors during cancel.
      }
    }
  }, [snapshot]);

  const handleAnalyze = useCallback(async () => {
    if (!snapshot || analyzing) return;
    setBannerError(null);
    setAnalyzing(true);
    const ac = new AbortController();
    analyzeAbortRef.current = ac;
    try {
      const res = await fivefoldApi.analyze(
        snapshot.session_id,
        {
          attacker: snapshot.to_move_color ?? 'black',
          run_vcf: true,
          run_vct: true,
          run_dfpn: snapshot.board_size <= 9,
          time_budget_ms: timeBudgetMs,
        },
        ac.signal,
      );
      setAnalysis(res);
    } catch (err) {
      if ((err as Error).name !== 'AbortError') {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      setAnalyzing(false);
    }
  }, [analyzing, snapshot, timeBudgetMs]);

  // Auto-trigger bot move when in Human vs Bot and it's the bot's seat, or in Engine vs Engine auto-run.
  useEffect(() => {
    if (!snapshot || snapshot.outcome || busyBot || activeTab === 'replay') return;
    if (snapshot.mode === 'human_vs_bot' && snapshot.active_seat !== snapshot.human_seat) {
      const t = window.setTimeout(() => {
        void handleBotMove();
      }, 120);
      return () => window.clearTimeout(t);
    }
    if (snapshot.mode === 'engine_vs_engine' && autoEngineRun) {
      const t = window.setTimeout(() => {
        void handleBotMove();
      }, 150);
      return () => window.clearTimeout(t);
    }
  }, [activeTab, autoEngineRun, busyBot, handleBotMove, snapshot]);

  // Global keyboard shortcuts (U=undo, A=analyze, B=bot move, I=inspect toggle).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'u' || e.key === 'U') {
        void handleUndo();
      } else if (e.key === 'a' || e.key === 'A') {
        void handleAnalyze();
      } else if (e.key === 'b' || e.key === 'B') {
        void handleBotMove();
      } else if (e.key === 'i' || e.key === 'I') {
        setInspectMode((v) => !v);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [handleAnalyze, handleBotMove, handleUndo]);

  const handleCellActivate = useCallback(
    async (c: Coord) => {
      if (!snapshot || activeTab === 'replay') return;
      if (inspectMode) {
        try {
          const expl = await fivefoldApi.explain(snapshot.session_id, c);
          setExplanation(expl);
          setBannerError(null);
        } catch (err) {
          setBannerError(err instanceof Error ? err.message : String(err));
        }
        return;
      }

      if (snapshot.phase.phase === 'soosyrv_propose5') {
        setDraftFifth((prev) => {
          const exists = prev.some((x) => x.row === c.row && x.col === c.col);
          if (exists) return prev.filter((x) => x.row !== c.row || x.col !== c.col);
          if (prev.length >= 8) return prev;
          return [...prev, c];
        });
        return;
      }

      if (snapshot.phase.phase === 'soosyrv_choose5') {
        await handleAction({ type: 'select_fifth_move', coord: c });
        return;
      }

      await handleAction({ type: 'place_stone', coord: c });
    },
    [activeTab, handleAction, inspectMode, snapshot],
  );

  const handleImportReplay = useCallback(
    async (format: string, content: string, profileSlug?: string) => {
      setImportError(null);
      try {
        const res = await fivefoldApi.importRecord({
          format,
          content,
          profile_slug: profileSlug,
        });
        setActiveReplay(res);
        setReplayPly(0);
      } catch (err) {
        setImportError(err instanceof Error ? err.message : String(err));
      }
    },
    [],
  );

  const handleExportCurrent = useCallback(async () => {
    if (!snapshot) return;
    try {
      const rec = await fivefoldApi.exportRecord(snapshot.session_id);
      const res = await fivefoldApi.importRecord({
        format: 'json',
        content: JSON.stringify(rec),
      });
      setActiveReplay(res);
      setReplayPly(res.steps.length - 1);
      setActiveTab('replay');
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [snapshot]);

  // Compute board view (live session vs replay scrubber).
  const displayBoard = useMemo(() => {
    if (activeTab === 'replay' && activeReplay) {
      const step = activeReplay.steps[replayPly];
      const n = activeReplay.record.board_size;
      const cells: StoneCellView[] = step.cells.map((color, idx) => {
        const row = Math.floor(idx / n);
        const col = idx % n;
        return {
          row,
          col,
          algebraic: `${String.fromCharCode(65 + col)}${n - row}`,
          color,
          forbidden_for_black: false,
          foul_label: null,
        };
      });
      return {
        boardSize: n,
        cells,
        lastMove: step.last_move,
      };
    }
    return {
      boardSize: snapshot?.board_size ?? 15,
      cells: snapshot?.cells ?? [],
      lastMove: snapshot?.last_move ?? null,
    };
  }, [activeReplay, activeTab, replayPly, snapshot]);

  const overlays: BoardOverlayMarkers = useMemo(() => {
    if (activeTab === 'replay') return {};
    const winningLine =
      snapshot?.outcome && snapshot.outcome.kind === 'win' ? snapshot.outcome.winning_line : [];
    const advice = analysis?.advice ?? snapshot?.last_advice;
    const suggestedMove =
      advice?.recommended_action.type === 'place_stone' ? advice.recommended_action.coord : null;
    return {
      gainSquares: highlightedThreat ? [highlightedThreat.gain_square] : [],
      costSquares: highlightedThreat ? highlightedThreat.cost_squares : [],
      restSquares: highlightedThreat ? highlightedThreat.rest_squares : [],
      witnessSquares: explanation?.witness_coords ?? activePuzzle?.forbidden_trap_squares ?? [],
      winningLine,
      proposedFifth: snapshot?.proposed_fifth_moves ?? [],
      selectedFifthDraft: draftFifth,
      suggestedMove,
    };
  }, [activePuzzle, activeTab, analysis, draftFifth, explanation, highlightedThreat, snapshot]);

  const currentProfileObj = useMemo(
    () => profiles.find((p) => p.slug === (snapshot?.profile.slug ?? selectedProfile)),
    [profiles, selectedProfile, snapshot],
  );

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <h1>Fivefold</h1>
          <span className="subtitle">Gomoku & Renju Tactical Proof Workbench</span>
        </div>

        <div className="wdl-bar" data-testid="session-wdl">
          <span className="mono-chip">
            W/D/L (Seat 1 / Draw / Seat 2):{' '}
            <strong>
              {snapshot?.session_wdl.player_one_wins ?? 0} / {snapshot?.session_wdl.draws ?? 0} /{' '}
              {snapshot?.session_wdl.player_two_wins ?? 0}
            </strong>
          </span>
          {health && (
            <span className="mono-chip" title={`Model SHA-256: ${health.model_sha256}`}>
              Model: {health.model_id}
            </span>
          )}
        </div>
      </header>

      <section className="control-strip">
        <label>
          Profile
          <select
            value={selectedProfile}
            data-testid="profile-select"
            onChange={(e) => {
              const slug = e.target.value;
              setSelectedProfile(slug);
              void startNewGame({ profileSlug: slug });
            }}
          >
            {profiles.map((p) => (
              <option key={p.slug} value={p.slug}>
                {p.display_name}
              </option>
            ))}
          </select>
        </label>

        <label>
          Mode
          <select
            value={selectedMode}
            data-testid="mode-select"
            onChange={(e) => {
              const md = e.target.value as SessionMode;
              setSelectedMode(md);
              void startNewGame({ mode: md });
            }}
          >
            <option value="human_vs_bot">Human vs Bot</option>
            <option value="human_vs_human">Human vs Human</option>
            <option value="engine_vs_engine">Engine vs Engine</option>
            <option value="practice">Practice Puzzle</option>
          </select>
        </label>

        {selectedMode === 'human_vs_bot' && (
          <label>
            Human Seat
            <select
              value={humanSeat}
              data-testid="human-seat-select"
              onChange={(e) => {
                const s = e.target.value as Seat;
                setHumanSeat(s);
                void startNewGame({ humanSeat: s });
              }}
            >
              <option value="player_one">Seat 1 (Opens)</option>
              <option value="player_two">Seat 2 (Swap Choice)</option>
            </select>
          </label>
        )}

        {selectedMode === 'engine_vs_engine' && (
          <>
            <label>
              Seat 1 Eval
              <select value={seat1Eval} onChange={(e) => setSeat1Eval(e.target.value as EngineEvalKind)}>
                <option value="classical">Classical</option>
                <option value="learned">Learned Policy+Value</option>
              </select>
            </label>
            <label>
              Seat 2 Eval
              <select value={seat2Eval} onChange={(e) => setSeat2Eval(e.target.value as EngineEvalKind)}>
                <option value="learned">Learned Policy+Value</option>
                <option value="classical">Classical</option>
              </select>
            </label>
          </>
        )}

        <label>
          Budget ({timeBudgetMs} ms)
          <input
            type="range"
            min={100}
            max={2500}
            step={100}
            value={timeBudgetMs}
            onChange={(e) => setTimeBudgetMs(Number(e.target.value))}
          />
        </label>

        <div className="action-buttons">
          <button type="button" className="btn btn-primary btn-sm" data-testid="new-game-btn" onClick={() => void startNewGame()}>
            New Game
          </button>
          <button type="button" className="btn btn-secondary btn-sm" data-testid="undo-btn" onClick={() => void handleUndo()}>
            Undo (U)
          </button>
          <button
            type="button"
            className={`btn btn-sm ${inspectMode ? 'btn-accent' : 'btn-ghost'}`}
            data-testid="inspect-toggle-btn"
            onClick={() => setInspectMode((v) => !v)}
          >
            {inspectMode ? 'Inspecting Squares (I)' : 'Inspect Square (I)'}
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            disabled={busyBot || !snapshot || !!snapshot.outcome}
            data-testid="bot-move-btn"
            onClick={() => void handleBotMove()}
          >
            {busyBot ? 'Thinking...' : 'Bot Move (B)'}
          </button>
          {selectedMode === 'engine_vs_engine' && (
            <button
              type="button"
              className="btn btn-accent btn-sm"
              data-testid="auto-engine-btn"
              onClick={() => setAutoEngineRun((v) => !v)}
            >
              {autoEngineRun ? 'Pause Match' : 'Auto-Play Match'}
            </button>
          )}
          {(busyBot || analyzing) && (
            <button type="button" className="btn btn-danger btn-sm" data-testid="cancel-btn" onClick={() => void handleCancel()}>
              Cancel
            </button>
          )}
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => void handleExportCurrent()}>
            Export to Replay
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            data-testid="open-help-btn"
            onClick={() => setHelpOpen(true)}
          >
            ? Rules &amp; Keys
          </button>
        </div>
      </section>

      {bannerError && (
        <div className="callout callout-error" role="alert" data-testid="banner-error">
          {bannerError}
        </div>
      )}

      <main className="workbench-grid">
        <div className="board-column">
          {snapshot && activeTab !== 'replay' && (
            <OpeningWizard
              snapshot={snapshot}
              draftFifthMoves={draftFifth}
              onAction={(act) => void handleAction(act)}
              onClearDraftFifth={() => setDraftFifth([])}
              disabled={busyBot}
            />
          )}

          {snapshot?.outcome && activeTab !== 'replay' && (
            <div className="callout callout-win" data-testid="game-outcome-banner">
              {snapshot.outcome.kind === 'win'
                ? `Winner: ${snapshot.outcome.winner_seat === 'player_one' ? 'Seat 1' : 'Seat 2'} (${snapshot.outcome.winner_color})`
                : 'Game Drawn (Board Full)'}
            </div>
          )}

          <BoardGrid
            boardSize={displayBoard.boardSize}
            cells={displayBoard.cells}
            lastMove={displayBoard.lastMove}
            cursor={cursor}
            onCursorChange={setCursor}
            onCellActivate={(c) => void handleCellActivate(c)}
            inspectMode={inspectMode}
            overlays={overlays}
            disabled={busyBot}
          />

          <div className="board-footer">
            <span className="mono-small" data-testid="state-zobrist">
              Root Zobrist: {snapshot?.root_zobrist_hex ?? '-'} | Current: {snapshot?.state_zobrist_hex ?? '-'}
            </span>
            <span className="muted">
              Keyboard: Arrow keys move cursor, Enter/Space places or inspects, U undo, A analyze, B bot move.
            </span>
          </div>
        </div>

        <div className="inspector-column">
          <nav className="tab-bar">
            {([
              ['play', 'Threats & Proofs'],
              ['practice', 'Practice Drills'],
              ['compare', 'Rule Compare & Telemetry'],
              ['replay', 'Replay & Import'],
              ['policies', 'Profile Policy Limits'],
            ] as const).map(([key, label]) => (
              <button
                key={key}
                type="button"
                data-testid={`tab-${key}`}
                className={`tab-btn ${activeTab === key ? 'active' : ''}`}
                onClick={() => setActiveTab(key)}
              >
                {label}
              </button>
            ))}
          </nav>

          {activeTab === 'play' && (
            <>
              <ThreatProofPanel
                boardSize={snapshot?.board_size ?? 15}
                analysis={analysis}
                lastAdvice={snapshot?.last_advice ?? null}
                explanation={explanation}
                analyzing={analyzing}
                onRunAnalysis={() => void handleAnalyze()}
                onHighlightThreat={setHighlightedThreat}
              />

              {snapshot && snapshot.history.length > 0 && (
                <section className="card">
                  <h3>Move History ({snapshot.history.length} plies)</h3>
                  <div className="history-chips">
                    {snapshot.history.map((h) => (
                      <span key={h.ply} className="mono-chip">
                        #{h.ply} {h.label}
                      </span>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}

          {activeTab === 'practice' && (
            <>
              <PracticePanel
                puzzles={puzzles}
                activePuzzleId={activePuzzle?.puzzle_id ?? null}
                onSelectPuzzle={(pz) => {
                  setSelectedProfile(pz.profile_slug);
                  setSelectedMode('practice');
                  setActiveTab('play');
                  void startNewGame({
                    profileSlug: pz.profile_slug,
                    mode: 'practice',
                    puzzle: pz,
                  });
                }}
              />
              <RenjuCurriculumPanel
                cases={renjuCurriculum}
                onLoadCase={async (tc) => {
                  setBannerError(null);
                  try {
                    const snap = await fivefoldApi.loadCurriculumCase(tc.id);
                    setSelectedProfile('renju-rif');
                    setSelectedMode('practice');
                    setSnapshot(snap);
                    setCursor(tc.probe);
                    const expl = await fivefoldApi.explain(snap.session_id, tc.probe);
                    setExplanation(expl);
                    setActiveTab('play');
                  } catch (e) {
                    setBannerError(e instanceof Error ? e.message : String(e));
                  }
                }}
              />
              <RifCatalogPanel
                openings={rifOpenings}
                onLoadOpening={async (o) => {
                  setBannerError(null);
                  try {
                    let cur = await fivefoldApi.createGame({
                      profile_slug: 'renju-rif',
                      mode: 'human_vs_human',
                      human_seat: 'player_one',
                      time_budget_ms: timeBudgetMs,
                      seat1_eval: seat1Eval,
                      seat2_eval: seat2Eval,
                    });
                    for (const mv of [o.move1, o.move2, o.move3]) {
                      cur = await fivefoldApi.applyAction(cur.session_id, {
                        type: 'place_stone',
                        coord: mv,
                      });
                    }
                    setSelectedProfile('renju-rif');
                    setSelectedMode('human_vs_human');
                    setSnapshot(cur);
                    setActiveTab('play');
                  } catch (e) {
                    setBannerError(e instanceof Error ? e.message : String(e));
                  }
                }}
              />
              <OpeningAtlasPanel
                entries={openingAtlas}
                onLoadEntry={async (entry) => {
                  setBannerError(null);
                  const slugMap: Record<string, string> = {
                    standard_swap2: 'standard-swap2',
                    renju_rif_soosyrv8: 'renju-rif-soosyrv8',
                    renju_rif_direct: 'renju-rif',
                    freestyle: 'freestyle',
                  };
                  const slug = slugMap[entry.profile_id] ?? 'standard-swap2';
                  try {
                    let cur = await fivefoldApi.createGame({
                      profile_slug: slug,
                      mode: 'human_vs_human',
                      human_seat: 'player_one',
                      time_budget_ms: timeBudgetMs,
                      seat1_eval: seat1Eval,
                      seat2_eval: seat2Eval,
                    });
                    for (let i = 0; i < entry.initial_moves.length; i += 1) {
                      if (i === 3 && cur.phase.phase === 'swap2_first_choice') {
                        cur = await fivefoldApi.applyAction(cur.session_id, {
                          type: 'swap_choice',
                          decision: 'place_two_more',
                        });
                      }
                      cur = await fivefoldApi.applyAction(cur.session_id, {
                        type: 'place_stone',
                        coord: entry.initial_moves[i],
                      });
                    }
                    setSelectedProfile(slug);
                    setSelectedMode('human_vs_human');
                    setSnapshot(cur);
                    setActiveTab('play');
                  } catch (e) {
                    setBannerError(e instanceof Error ? e.message : String(e));
                  }
                }}
              />
            </>
          )}

          {activeTab === 'compare' && (
            <>
              <ProfileComparisonPanel
                liveCompare={liveCompare}
                counterexamples={counterexamples}
                onRefreshCompare={() => {
                  if (snapshot) {
                    void fivefoldApi.compareProfiles(snapshot.session_id).then(setLiveCompare);
                  }
                }}
              />
              <EvaluationTelemetryPanel
                classicalEval={snapshot?.classical_eval ?? null}
                swapAdvisor={swapAdvisor}
                onRefreshSwapEval={() => {
                  if (snapshot) {
                    void fivefoldApi.swapEval(snapshot.session_id).then(setSwapAdvisor);
                  }
                }}
                onLoadFen={async (fen) => {
                  setFenError(null);
                  try {
                    const snap = await fivefoldApi.fromFen(fen, selectedMode);
                    setSnapshot(snap);
                    setActiveTab('play');
                  } catch (e) {
                    setFenError(e instanceof Error ? e.message : String(e));
                  }
                }}
                fenError={fenError}
              />
              <MultiPvExplorer
                data={multiPvData}
                bookEntries={openingBook}
                onRefreshMultiPv={() => {
                  if (snapshot) {
                    void fivefoldApi.multiPv(snapshot.session_id).then(setMultiPvData);
                  }
                }}
                onLoadBookEntry={async (entry) => {
                  setBannerError(null);
                  const slugMap: Record<string, string> = {
                    standard_swap2: 'standard-swap2',
                    renju_rif_soosyrv8: 'renju-rif-soosyrv8',
                    renju_rif_direct: 'renju-rif',
                    freestyle: 'freestyle',
                  };
                  const slug = slugMap[entry.profile_id] ?? 'standard-swap2';
                  try {
                    let cur = await fivefoldApi.createGame({
                      profile_slug: slug,
                      mode: 'human_vs_human',
                      human_seat: 'player_one',
                      time_budget_ms: timeBudgetMs,
                      seat1_eval: seat1Eval,
                      seat2_eval: seat2Eval,
                    });
                    for (let i = 0; i < entry.moves.length; i += 1) {
                      if (i === 3 && cur.phase.phase === 'swap2_first_choice') {
                        cur = await fivefoldApi.applyAction(cur.session_id, {
                          type: 'swap_choice',
                          decision: 'place_two_more',
                        });
                      }
                      cur = await fivefoldApi.applyAction(cur.session_id, {
                        type: 'place_stone',
                        coord: entry.moves[i],
                      });
                    }
                    setSelectedProfile(slug);
                    setSelectedMode('human_vs_human');
                    setSnapshot(cur);
                    setMultiPvData(null);
                    setActiveTab('play');
                  } catch (e) {
                    setBannerError(e instanceof Error ? e.message : String(e));
                  }
                }}
              />
              <ArenaStatsPanel
                quickMatch={quickMatch}
                running={runningQuickMatch}
                onRunQuickMatch={(games) => {
                  setRunningQuickMatch(true);
                  void fivefoldApi
                    .quickMatch({ games, max_plies: 28 })
                    .then(setQuickMatch)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setRunningQuickMatch(false));
                }}
              />
              <TrainingMetricsPanel
                calibration={calibration}
                loading={loadingCalib}
                onRefreshCalibration={() => {
                  setLoadingCalib(true);
                  void fivefoldApi
                    .calibration()
                    .then(setCalibration)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setLoadingCalib(false));
                }}
              />
              <VariationTreePanel
                variations={variations}
                auditLog={auditLog}
                loadingVariations={loadingVariations}
                loadingAudit={loadingAuditLog}
                onRefreshVariations={() => {
                  if (!snapshot) return;
                  setLoadingVariations(true);
                  void fivefoldApi
                    .gameVariations(snapshot.session_id)
                    .then(setVariations)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setLoadingVariations(false));
                }}
                onRunAuditLog={() => {
                  if (!snapshot) return;
                  setLoadingAuditLog(true);
                  void fivefoldApi
                    .gameAuditLog(snapshot.session_id, 9)
                    .then(setAuditLog)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setLoadingAuditLog(false));
                }}
              />
              <ThreatHeatmapPanel
                data={spatialHeatmap}
                loading={loadingHeatmap}
                onRefresh={() => {
                  if (!snapshot) return;
                  setLoadingHeatmap(true);
                  void fivefoldApi
                    .spatialHeatmap(snapshot.session_id)
                    .then(setSpatialHeatmap)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setLoadingHeatmap(false));
                }}
              />
              <MatchTelemetryCharts
                eloRows={quickMatch?.rollup.elo_rows ?? []}
                calibration={calibration}
              />
              <SgfAnnotationPanel
                data={sgfTraps}
                loading={loadingSgfTraps}
                onRefresh={() => {
                  if (!snapshot) return;
                  setLoadingSgfTraps(true);
                  void fivefoldApi
                    .sgfAndTraps(snapshot.session_id)
                    .then(setSgfTraps)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setLoadingSgfTraps(false));
                }}
              />
              <SwissStandingsPanel
                report={swissReport}
                running={runningSwiss}
                onRunSwiss={(rounds) => {
                  setRunningSwiss(true);
                  void fivefoldApi
                    .swissTournament({ profile_slug: selectedProfile, rounds })
                    .then(setSwissReport)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)))
                    .finally(() => setRunningSwiss(false));
                }}
              />
              <BoardGeometryPanel
                serverTelemetry={serverTelemetry}
                profile={currentProfileObj ?? null}
                onRefreshTelemetry={() => {
                  void fivefoldApi
                    .serverMetrics()
                    .then(setServerTelemetry)
                    .catch((e) => setBannerError(e instanceof Error ? e.message : String(e)));
                }}
              />
            </>
          )}

          {activeTab === 'replay' && (
            <ReplayPanel
              profiles={profiles}
              samples={samples}
              activeReplay={activeReplay}
              replayPly={replayPly}
              onReplayLoaded={setActiveReplay}
              onStepChange={setReplayPly}
              onImport={handleImportReplay}
              importError={importError}
            />
          )}

          {activeTab === 'policies' && currentProfileObj && (
            <section className="card" data-testid="policy-limits-card">
              <h3>{currentProfileObj.display_name}</h3>
              <p className="mono-small">
                Slug: {currentProfileObj.slug} | Version: {currentProfileObj.version}
              </p>
              <p>{currentProfileObj.tournament_claim_mapping}</p>
              <h4>Explicit Policy & Proof Scope Limits</h4>
              <ul className="detail-list">
                {currentProfileObj.policy_limits.map((lim, i) => (
                  <li key={i}>{lim}</li>
                ))}
              </ul>
            </section>
          )}
        </div>
      </main>
      <KeyboardHelpModal open={helpOpen} onClose={() => setHelpOpen(false)} />
    </div>
  );
};
