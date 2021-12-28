import React from 'react';
import type { GameAuditLogResponse, GameVariationResponse } from '../types/api';

interface VariationTreePanelProps {
  variations: GameVariationResponse | null;
  auditLog: GameAuditLogResponse | null;
  loadingVariations: boolean;
  loadingAudit: boolean;
  onRefreshVariations: () => void;
  onRunAuditLog: () => void;
}

export const VariationTreePanel: React.FC<VariationTreePanelProps> = ({
  variations,
  auditLog,
  loadingVariations,
  loadingAudit,
  onRefreshVariations,
  onRunAuditLog,
}) => {
  return (
    <section className="card" data-testid="variation-tree-panel">
      <div className="card-header">
        <h3>Variation Tape, SGF & Proof Audit</h3>
        <div className="btn-row">
          <button
            type="button"
            className="btn btn-sm"
            disabled={loadingVariations}
            onClick={onRefreshVariations}
            data-testid="refresh-variations-btn"
          >
            {loadingVariations ? 'Building...' : 'Inspect Tape & SGF'}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={loadingAudit}
            onClick={onRunAuditLog}
            data-testid="run-audit-log-btn"
          >
            {loadingAudit ? 'Auditing...' : 'Run Dependency Audit'}
          </button>
        </div>
      </div>

      {variations && (
        <div className="advice-box">
          <p className="mono-small">
            Plies: {variations.ply_count} | Diff Tape Integrity:{' '}
            {variations.tape_integrity_ok ? 'VERIFIED' : 'FAILED'} | Top Intersections:{' '}
            {variations.threat_matrix.top_intersections.length}
          </p>
          <p className="mono-small">Compact FEN: {variations.compact_fen}</p>
          <pre className="code-preview">{variations.sgf}</pre>
          <pre className="code-preview">{variations.ascii_board}</pre>
        </div>
      )}

      {auditLog && (
        <div className="sub-section">
          <h4>Proof DAG & Lemma Trace ({auditLog.report.status_label})</h4>
          <p className="mono-small">
            DAG Nodes: {auditLog.report.total_dag_nodes} | Max Depth: {auditLog.report.max_depth} | SHA-256 Valid:{' '}
            {String(auditLog.report.sha256_valid)} | Dependency Roots: {auditLog.dependency_roots_evaluated}
          </p>
          {auditLog.trace_steps.length > 0 && (
            <div className="candidate-list">
              {auditLog.trace_steps.slice(0, 8).map((step) => (
                <span key={`${step.node_id}-${step.depth}`} className="mono-chip">
                  d{step.depth}: {step.attacker_algebraic} ({step.category})
                </span>
              ))}
            </div>
          )}
        </div>
      )}

      {!variations && !auditLog && (
        <p className="muted">
          Inspect delta-tape Zobrist integrity, multi-branch SGF output, and dependency threat-tree lemma logs.
        </p>
      )}
    </section>
  );
};
