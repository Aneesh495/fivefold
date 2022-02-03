import React from 'react';
import type { SgfAndTrapsResponse } from '../types/api';

interface SgfAnnotationPanelProps {
  data: SgfAndTrapsResponse | null;
  loading: boolean;
  onRefresh: () => void;
}

export const SgfAnnotationPanel: React.FC<SgfAnnotationPanelProps> = ({
  data,
  loading,
  onRefresh,
}) => {
  return (
    <section className="card" data-testid="sgf-annotation-panel">
      <div className="card-header">
        <h3>Annotated Tournament SGF &amp; Swap Trap Check</h3>
        <button
          type="button"
          className="btn btn-sm"
          disabled={loading}
          onClick={onRefresh}
          data-testid="refresh-sgf-traps-btn"
        >
          {loading ? 'Analyzing...' : 'Export SGF & Traps'}
        </button>
      </div>

      {data ? (
        <div className="advice-box">
          <p className="callout callout-info">
            Trap Decision: <strong>{data.swap_traps.recommended_swap}</strong> |{' '}
            {data.swap_traps.explanation}
          </p>
          <p className="mono-small">
            Plies: {data.export.total_plies} | Swap Occurred: {String(data.export.swap_occurred)} |
            Black Forced VCF/VCT: {String(data.swap_traps.black_has_forced_vcf)}/
            {String(data.swap_traps.black_has_forced_vct)}
          </p>
          <pre className="code-preview">{data.export.sgf_text}</pre>
          <pre className="code-preview">{data.export.markdown_table}</pre>
        </div>
      ) : (
        <p className="muted">
          Generate annotated SGF v4 with Swap2/Soosyrv phase comments and shallow VCF/VCT trap checks.
        </p>
      )}
    </section>
  );
};
