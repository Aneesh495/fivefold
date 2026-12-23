import assert from 'node:assert/strict';
import { test, mock } from 'node:test';
import { ApiRequestError, fivefoldApi } from '../src/api/client.ts';

test('non-JSON error responses retain HTTP status', async () => {
  mock.method(globalThis, 'fetch', async () => new Response('<h1>Gateway</h1>', { status: 502 }));
  try {
    await assert.rejects(fivefoldApi.health(), /HTTP 502: <h1>Gateway<\/h1>/);
  } finally {
    mock.restoreAll();
  }
});

test('structured API errors and valid responses survive', async () => {
  const fetch = mock.method(globalThis, 'fetch', async () => new Response(
    JSON.stringify({ error: 'Unknown game', code: 'missing' }), { status: 404 },
  ));
  try {
    await assert.rejects(fivefoldApi.health(), error =>
      error instanceof ApiRequestError && error.code === 'missing' && error.message === 'Unknown game');
    fetch.mock.mockImplementation(async () => Response.json({ status: 'ok' }));
    assert.deepEqual(await fivefoldApi.health(), { status: 'ok' });
    fetch.mock.mockImplementation(async () => new Response('invalid JSON'));
    await assert.rejects(fivefoldApi.health(), SyntaxError);
  } finally {
    mock.restoreAll();
  }
});
