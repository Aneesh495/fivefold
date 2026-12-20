import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

const source = readFileSync(new URL('../src/components/BoardGrid.tsx', import.meta.url), 'utf8');
const js = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.React, esModuleInterop: true },
}).outputText;

function boardAt(initial) {
  const effects = [];
  const cells = new Map();
  const moves = [];
  let cursor = initial;
  let focused = null;
  let current = new EventTarget();
  current.querySelector = (selector) => cells.get(selector.split('"')[1]);
  const react = {
    useRef: () => ({ current }),
    useEffect: (effect) => effects.push(effect),
    createElement(type, props, ...children) {
      if (props?.['data-coord']) {
        cells.set(props['data-coord'], {
          props,
          focus() { focused = props['data-coord']; props.onFocus?.(); },
        });
      }
      return { type, props, children };
    },
  };
  const exports = {};
  runInNewContext(js, { exports, require(name) { assert.equal(name, 'react'); return react; } });
  function render() {
    // Replace the component's old listener on re-render, as React effect cleanup does.
    if (render.cleanup) render.cleanup();
    exports.BoardGrid({
      boardSize: 9, cells: [], lastMove: null, cursor, overlays: {},
      onCursorChange: (next) => { cursor = next; },
      onCellActivate: ({ row, col }) => moves.push(`${row},${col}`),
    });
    render.cleanup = effects.pop()();
  }
  render();
  return {
    cells, moves, get focused() { return focused; },
    focus(key) { cells.get(key).focus(); render(); },
    press(key, repeat = false) {
      const event = new Event('keydown', { cancelable: true });
      Object.assign(event, { key, repeat });
      current.dispatchEvent(event);
      render();
      return event.defaultPrevented;
    },
  };
}

test('enter places a stone on the cell that received focus, not the old visual cursor', () => {
  const board = boardAt({ row: 4, col: 4 });
  board.focus('2,7');
  assert.equal(board.press('Enter'), true);
  assert.deepEqual(board.moves, ['2,7']);
});

test('only the current cell is in the tab order; arrows move both focus and activation', () => {
  const board = boardAt({ row: 4, col: 4 });
  const tabbable = () => [...board.cells.entries()].filter(([, cell]) => cell.props.tabIndex === 0).map(([key]) => key);
  assert.deepEqual(tabbable(), ['4,4']);
  board.focus('4,4');
  assert.equal(board.press('ArrowRight'), true);
  assert.equal(board.focused, '4,5');
  assert.deepEqual(tabbable(), ['4,5']);
  board.press(' ');
  assert.deepEqual(board.moves, ['4,5']);
});

test('holding an activation key cannot repeatedly toggle a proposed square', () => {
  for (const key of ['Enter', ' ']) {
    const board = boardAt({ row: 4, col: 4 });
    board.focus('4,4');
    assert.equal(board.press(key), true);
    assert.equal(board.press(key, true), true);
    assert.equal(board.press(key, true), true);
    assert.deepEqual(board.moves, ['4,4']);
    assert.equal(board.press('ArrowRight', true), true);
    assert.equal(board.focused, '4,5');
  }
});
