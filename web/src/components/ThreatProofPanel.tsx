import React, { useState } from 'react';
import { ProofGraphSvg } from './ProofGraphSvg';
import type {
  BoardAnalysisResponse,
  CellExplanation,
  Coord,
  EngineAdvice,
  ProofCertificate,
  ProofVerificationResult,
  ThreatInstance,
} from '../types/api';

interface ThreatProofPanelProps {
  boardSize: number;
  analysis: BoardAnalysisResponse | null;
  lastAdvice: EngineAdvice | null;
  explanation: CellExplanation | null;
  analyzing: boolean;
  onRunAnalysis: () => void;
  onHighlightThreat: (t: ThreatInstance | null) => void;
}

function fmtCoord(c: Coord, n: number): string {
  return `${String.fromCharCode(65 + c.col)}${n - c.row}`;
}

export const ThreatProofPanel: React.FC<ThreatProofPanelProps> = ({
  boardSize,
  analysis,
  lastAdvice,
  explanation,
  analyzing,
  onRunAnalysis,
  onHighlightThreat,
}) => {
  const [selectedCertTab, setSelectedCertTab] = useState<'vcf' | 'vct' | 'dfpn'>('vcf');

  const activeCert: { cert: ProofCertificate | null; ver: ProofVerificationResult | null } = (() => {
    if (!analysis) return { cert: null, ver: null };
    if (selectedCertTab === 'vcf') return { cert: analysis.vcf_certificate, ver: analysis.vcf_verification };
    if (selectedCertTab === 'vct') return { cert: analysis.vct_certificate, ver: analysis.vct_verification };
    return { cert: analysis.dfpn_certificate, ver: analysis.dfpn_verification };
  })();

  const advice = analysis?.advice ?? lastAdvice;

  return (
    <div className="panel-stack" data-testid="threat-proof-panel">
      {/* Advice / Proof Status Card */}
      <section className="card">
        <div className="card-header">
          <h3>Proof Status and Engine Advice</h3>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={analyzing}
            data-testid="analyze-btn"
            onClick={onRunAnalysis}
          >
            {analyzing ? 'Analyzing...' : 'Analyze Threats & Proofs'}
          </button>
        </div>

        {advice ? (
          <div className="advice-box">
            <div className="badge-row">
              <span
                className={`status-badge ${
                  advice.certainty === 'certified_proof' ? 'badge-proved' : 'badge-heuristic'
                }`}
                data-testid="advice-certainty-badge"
              >
                {advice.certainty === 'certified_proof'
                  ? 'Certified Tactical Proof'
                  : advice.certainty === 'opening_protocol_decision'
                  ? 'Opening Protocol Action'
                  : 'Unresolved Bounded Search (Heuristic Advice)'}
              </span>
              <span className="mono-chip">
                Depth {advice.completed_depth} | {advice.nodes_explored} nodes | {advice.elapsed_ms} ms
              </span>
              {advice.timed_out && <span className="status-badge badge-warn">Time/Node Cap Reached</span>}
            </div>
            <p className="advice-summary">{advice.summary}</p>
            {advice.top_candidates.length > 0 && (
              <div className="candidate-list">
                {advice.top_candidates.map((cand) => (
                  <span key={cand.algebraic} className="mono-chip">
                    {cand.algebraic}: {cand.score_cp > 0 ? `+${cand.score_cp}` : cand.score_cp} cp
                  </span>
                ))}
              </div>
            )}
          </div>
        ) : (
          <p className="muted">Run analysis or request a bot move to inspect exact proof vs heuristic bounds.</p>
        )}
      </section>

      {/* Square Legality / Illegal Explanation Card */}
      {explanation && (
        <section className="card" data-testid="cell-explanation-card">
          <div className="card-header">
            <h3>Square Explanation: {explanation.algebraic}</h3>
            <span className={`status-badge ${explanation.is_legal ? 'badge-proved' : 'badge-illegal'}`}>
              {explanation.is_legal ? 'Legal' : 'Illegal'}
            </span>
          </div>
          <p className="advice-summary">{explanation.headline}</p>
          {explanation.apparent_only_three && (
            <p className="callout callout-info">
              Apparent double-three resolved: recursive straight-four check proved one three cannot legally promote.
            </p>
          )}
          {explanation.win_precedence_override && (
            <p className="callout callout-info">
              Exact-5 win precedence overrides simultaneous foul on another axis.
            </p>
          )}
          {explanation.details.length > 0 && (
            <ul className="detail-list">
              {explanation.details.map((d, i) => (
                <li key={i}>{d}</li>
              ))}
            </ul>
          )}
        </section>
      )}

      {/* Threats & Forced Replies Explorer */}
      {analysis && (
        <section className="card">
          <div className="card-header">
            <h3>Threats & Forced Replies ({analysis.attacker})</h3>
            <span className="mono-chip">
              {analysis.threat_analysis.attacker_threats.length} attacker threats |{' '}
              {analysis.threat_analysis.defender_immediate_fives.length} opp 5s
            </span>
          </div>

          {analysis.threat_analysis.attacker_threats.length === 0 ? (
            <p className="muted">No immediate 3/4/5 forcing threats found for {analysis.attacker}.</p>
          ) : (
            <div className="threat-list">
              {analysis.threat_analysis.attacker_threats.slice(0, 10).map((t, idx) => (
                <button
                  key={`${t.gain_square.row}-${t.gain_square.col}-${idx}`}
                  type="button"
                  className="threat-row"
                  onMouseEnter={() => onHighlightThreat(t)}
                  onMouseLeave={() => onHighlightThreat(null)}
                  onClick={() => onHighlightThreat(t)}
                >
                  <span className="threat-cat">{t.category}</span>
                  <span>Gain: <strong>{fmtCoord(t.gain_square, boardSize)}</strong></span>
                  <span className="muted">
                    Cost: {t.cost_squares.map((c) => fmtCoord(c, boardSize)).join(', ') || 'none (unstoppable)'}
                  </span>
                </button>
              ))}
            </div>
          )}

          {analysis.threat_analysis.overlapping_defenses.length > 0 && (
            <div className="sub-section">
              <h4>Overlapping Defenses & Counter-Threats</h4>
              <div className="candidate-list">
                {analysis.threat_analysis.overlapping_defenses.slice(0, 8).map((d) => (
                  <span key={`${d.coord.row}-${d.coord.col}`} className="mono-chip">
                    {fmtCoord(d.coord, boardSize)} (blocks {d.threats_blocked}
                    {d.creates_counter_four ? ', +counter4' : ''}
                    {d.creates_counter_five ? ', +WIN5' : ''}
                    {!d.is_legal_for_defender ? ', FORBIDDEN' : ''})
                  </span>
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {/* Proof DAG Explorer */}
      {analysis && (
        <section className="card" data-testid="proof-dag-card">
          <div className="card-header">
            <h3>Proof Certificates & DAG Verifier</h3>
            <div className="tab-pills">
              {(['vcf', 'vct', 'dfpn'] as const).map((t) => (
                <button
                  key={t}
                  type="button"
                  className={`pill-btn ${selectedCertTab === t ? 'active' : ''}`}
                  onClick={() => setSelectedCertTab(t)}
                >
                  {t.toUpperCase()}
                </button>
              ))}
            </div>
          </div>

          {activeCert.cert ? (
            <div className="dag-box">
              <div className="badge-row">
                <span className={`status-badge ${activeCert.cert.status.status === 'unresolved' ? 'badge-heuristic' : 'badge-proved'}`}>
                  {activeCert.cert.status.status}
                </span>
                {activeCert.ver && (
                  <span className={`status-badge ${activeCert.ver.passed ? 'badge-proved' : 'badge-illegal'}`}>
                    Oracle Verifier: {activeCert.ver.passed ? 'PASSED' : 'FAILED'}
                  </span>
                )}
              </div>
              <p className="mono-small">
                Root Zobrist: {activeCert.cert.root_zobrist_hex} | Nodes: {activeCert.cert.dag.nodes.length} | Explored:{' '}
                {activeCert.cert.nodes_explored}
              </p>
              {activeCert.ver && <p className="muted">{activeCert.ver.detail}</p>}
              {activeCert.cert.status.status !== 'unresolved' && (
                <>
                  <ProofGraphSvg certificate={activeCert.cert} />
                  <div className="dag-nodes">
                    {activeCert.cert.dag.nodes.slice(0, 12).map((n) => (
                      <div key={n.id} className="dag-node-row">
                        <span className="mono-chip">#{n.id} {n.node_kind}</span>
                        <span>{n.to_move}</span>
                        <span className="muted">{n.reduction_lemma}</span>
                        <span className="mono-small">
                          {n.children.map((e) => `${fmtCoord(e.move_played, boardSize)}->#${e.child_id}`).join(' ')}
                        </span>
                      </div>
                    ))}
                  </div>
                </>
              )}
            </div>
          ) : (
            <p className="muted">
              {selectedCertTab === 'dfpn'
                ? 'DFPN exhaustive check runs automatically on bounded small boards (<= 9x9).'
                : 'No certificate generated for this search mode.'}
            </p>
          )}
        </section>
      )}
    </div>
  );
};
