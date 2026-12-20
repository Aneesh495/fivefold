import React, { useEffect, useRef } from 'react';
import type { Color, Coord, StoneCellView } from '../types/api';

export interface BoardOverlayMarkers {
  gainSquares?: Coord[];
  costSquares?: Coord[];
  restSquares?: Coord[];
  witnessSquares?: Coord[];
  winningLine?: Coord[];
  proposedFifth?: Coord[];
  selectedFifthDraft?: Coord[];
  suggestedMove?: Coord | null;
}

interface BoardGridProps {
  boardSize: number;
  cells: StoneCellView[];
  lastMove: Coord | null;
  cursor: Coord;
  onCursorChange: (c: Coord) => void;
  onCellActivate: (c: Coord) => void;
  inspectMode: boolean;
  overlays: BoardOverlayMarkers;
  disabled?: boolean;
}

function coordEq(a: Coord | null | undefined, b: Coord): boolean {
  return !!a && a.row === b.row && a.col === b.col;
}

function coordIn(list: Coord[] | undefined, c: Coord): boolean {
  return !!list && list.some((x) => x.row === c.row && x.col === c.col);
}

function starPointsFor(n: number): Coord[] {
  if (n === 15) {
    return [
      { row: 3, col: 3 },
      { row: 3, col: 11 },
      { row: 7, col: 7 },
      { row: 11, col: 3 },
      { row: 11, col: 11 },
    ];
  }
  if (n === 9) {
    return [
      { row: 2, col: 2 },
      { row: 2, col: 6 },
      { row: 4, col: 4 },
      { row: 6, col: 2 },
      { row: 6, col: 6 },
    ];
  }
  if (n === 7 || n === 5) {
    const mid = Math.floor(n / 2);
    return [{ row: mid, col: mid }];
  }
  return [];
}

export const BoardGrid: React.FC<BoardGridProps> = ({
  boardSize,
  cells,
  lastMove,
  cursor,
  onCursorChange,
  onCellActivate,
  inspectMode,
  overlays,
  disabled = false,
}) => {
  const boardRef = useRef<HTMLDivElement>(null);
  const row = Math.max(0, Math.min(cursor.row, boardSize - 1));
  const col = Math.max(0, Math.min(cursor.col, boardSize - 1));
  const stars = starPointsFor(boardSize);
  const colLabels = Array.from({ length: boardSize }, (_, i) => String.fromCharCode(65 + i));

  useEffect(() => {
    const el = boardRef.current;
    if (!el) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (disabled) return;
      let next: Coord | null = null;
      if (e.key === 'ArrowUp') {
        next = { row: (row + boardSize - 1) % boardSize, col };
      } else if (e.key === 'ArrowDown') {
        next = { row: (row + 1) % boardSize, col };
      } else if (e.key === 'ArrowLeft') {
        next = { row, col: (col + boardSize - 1) % boardSize };
      } else if (e.key === 'ArrowRight') {
        next = { row, col: (col + 1) % boardSize };
      } else if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        // A held key can emit repeats. Do not place or toggle another move.
        if (!e.repeat) onCellActivate({ row, col });
        return;
      }
      if (next) {
        e.preventDefault();
        const cell = el.querySelector<HTMLButtonElement>(`[data-coord="${next.row},${next.col}"]`);
        if (cell) cell.focus();
        else onCursorChange(next);
      }
    };
    el.addEventListener('keydown', onKeyDown);
    return () => el.removeEventListener('keydown', onKeyDown);
  }, [boardSize, col, disabled, onCellActivate, onCursorChange, row]);

  const cellMap = new Map<string, StoneCellView>();
  for (const cell of cells) {
    cellMap.set(`${cell.row},${cell.col}`, cell);
  }

  return (
    <div
      ref={boardRef}
      role="grid"
      aria-label={`${boardSize} by ${boardSize} Gomoku board`}
      data-testid="board-grid"
      className={`board-wrapper ${inspectMode ? 'inspect-cursor' : ''}`}
    >
      <div className="board-col-headers" style={{ gridTemplateColumns: `28px repeat(${boardSize}, minmax(0, 1fr))` }}>
        <span />
        {colLabels.map((lbl) => (
          <span key={lbl} className="coord-label">
            {lbl}
          </span>
        ))}
      </div>

      <div className="board-rows">
        {Array.from({ length: boardSize }, (_, r) => {
          const rowNum = boardSize - r;
          return (
            <div
              key={r}
              role="row"
              className="board-row"
              style={{ gridTemplateColumns: `28px repeat(${boardSize}, minmax(0, 1fr))` }}
            >
              <span className="coord-label row-num">{rowNum}</span>
              {Array.from({ length: boardSize }, (_, c) => {
                const coord: Coord = { row: r, col: c };
                const cell = cellMap.get(`${r},${c}`);
                const color: Color | null = cell?.color ?? null;
                const isLast = coordEq(lastMove, coord);
                const isCursor = r === row && c === col;
                const isWin = coordIn(overlays.winningLine, coord);
                const isGain = coordIn(overlays.gainSquares, coord);
                const isCost = coordIn(overlays.costSquares, coord);
                const isRest = coordIn(overlays.restSquares, coord);
                const isWitness = coordIn(overlays.witnessSquares, coord);
                const isProposed5 = coordIn(overlays.proposedFifth, coord);
                const isDraft5 = coordIn(overlays.selectedFifthDraft, coord);
                const isSuggested = coordEq(overlays.suggestedMove, coord);
                const isStar = coordIn(stars, coord);

                const classNames = ['board-cell'];
                if (isCursor) classNames.push('is-cursor');
                if (isWin) classNames.push('is-winning-cell');
                if (isGain) classNames.push('is-gain-cell');
                if (isCost) classNames.push('is-cost-cell');
                if (isRest) classNames.push('is-rest-cell');
                if (isWitness) classNames.push('is-witness-cell');
                if (isProposed5 || isDraft5) classNames.push('is-proposed5-cell');
                if (isSuggested) classNames.push('is-suggested-cell');

                const alg = cell?.algebraic ?? `${colLabels[c]}${rowNum}`;
                return (
                  <button
                    key={c}
                    type="button"
                    role="gridcell"
                    tabIndex={isCursor ? 0 : -1}
                    onFocus={() => {
                      if (!isCursor) onCursorChange(coord);
                    }}
                    data-coord={`${r},${c}`}
                    data-alg={alg}
                    aria-label={`${alg}${color ? ` ${color}` : ''}${cell?.forbidden_for_black ? ' forbidden' : ''}`}
                    className={classNames.join(' ')}
                    onClick={() => {
                      onCursorChange(coord);
                      if (!disabled) {
                        onCellActivate(coord);
                      }
                    }}
                  >
                    <span className="grid-crosshair" />
                    {isStar && !color && <span className="star-dot" />}
                    {color && (
                      <span className={`stone stone-${color} ${isLast ? 'stone-last' : ''}`}>
                        {isLast && <span className="last-dot" />}
                      </span>
                    )}
                    {!color && cell?.forbidden_for_black && (
                      <span className="forbidden-mark" title={cell.foul_label ?? 'Forbidden'}>
                        X
                      </span>
                    )}
                    {!color && isSuggested && !cell?.forbidden_for_black && (
                      <span className="suggested-ring" title="Engine Best Advice" />
                    )}
                    {!color && (isProposed5 || isDraft5) && (
                      <span className="fifth-badge">5</span>
                    )}
                  </button>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
};
