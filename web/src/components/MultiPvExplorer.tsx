import React from 'react';
import type { MultiPvResponse, OpeningBookEntry } from '../types/api';

interface MultiPvExplorerProps {
  data: MultiPvResponse | null;
  bookEntries: OpeningBookEntry[];
  onRefreshMultiPv: () => void;
  onLoadBookEntry: (entry: OpeningBookEntry) => void;
}

export const MultiPvExplorer: React.FC<MultiPvExplorerProps> = ({
  data,
  bookEntries,
  onRefreshMultiPv,
  onLoadBookEntry,
}) => {
  return (
    <div className="panel-stack" data-testid="multipv-explorer">
      <section className="card">
        <div className="card-header">
          <h3>Multi-PV Lines, Refutations & Motifs</h3>
          <button type="button" className="btn btn-primary btn-sm" onClick={onRefreshMultiPv}>
            Run Multi-PV Scan
          </button>
        </div>

        {data ? (
          <div className="advice-box">
            {data.book_match && (
              <p className="callout callout-info">
                Opening Book Match: <strong>{data.book_match.name}</strong> - {data.book_match.expected_balance}
              </p>
            )}
            {data.lines.length > 0 && (
              <div className="threat-list">
                {data.lines.map((line) => (
                  <div key={line.rank} className="threat-row">
                    <span>
                      <strong>#{line.rank} {line.algebraic}</strong> ({line.score_cp > 0 ? `+${line.score_cp}` : line.score_cp} cp, d={line.depth})
                    </span>
                    <span className="mono-small">{line.continuation_algebraic.join(' -> ')}</span>
                  </div>
                ))}
              </div>
            )}
            {data.refutations.length > 0 && (
              <div className="sub-section">
                <h4>Defensive VCF Survival Check</h4>
                <div className="candidate-list">
                  {data.refutations.slice(0, 8).map((r) => (
                    <span key={r.algebraic} className="mono-chip">
                      {r.algebraic}: {r.survives_vcf ? 'Survives VCF' : 'Refuted by VCF'}
                    </span>
                  ))}
                </div>
              </div>
            )}
            {data.motifs.length > 0 && (
              <div className="sub-section">
                <h4>Detected Tactical Motifs</h4>
                <div className="candidate-list">
                  {data.motifs.slice(0, 8).map((m, i) => (
                    <span key={i} className="mono-chip" title={m.description}>
                      {m.algebraic}: {m.kind}
                    </span>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : (
          <p className="muted">Run Multi-PV Scan to inspect top candidate continuations and defensive VCF survival.</p>
        )}
      </section>

      <section className="card">
        <h3>Curated Swap2 & Soosyrv-8 Opening Book</h3>
        <div className="puzzle-list">
          {bookEntries.map((b) => (
            <button
              key={b.id}
              type="button"
              className="puzzle-item"
              onClick={() => onLoadBookEntry(b)}
            >
              <div className="puzzle-top">
                <strong>{b.name}</strong>
                <span className="mono-chip">{b.moves.length} stones</span>
              </div>
              <p className="muted">{b.expected_balance} - {b.notes}</p>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
};
