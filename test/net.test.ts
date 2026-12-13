import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getJson } from '../src/net.ts';

// a fake fetch that plays back a script: a number is an HTTP status, 'down' is a network error
function scripted(...steps: (number | 'down')[]) {
  let calls = 0;
  const fetchFn = (async () => {
    const s = steps[Math.min(calls++, steps.length - 1)];
    if (s === 'down') throw new TypeError('fetch failed');
    return new Response(JSON.stringify({ ok: s }), { status: s });
  }) as typeof fetch;
  return { fetchFn, calls: () => calls };
}
const fast = { waitMs: 0 };

describe('getJson', () => {
  it('retries network errors, 429 and 5xx, then returns the body', async () => {
    const f = scripted('down', 429, 503, 200);
    assert.deepEqual(await getJson('https://x.test/a', {}, { ...fast, tries: 4, fetchFn: f.fetchFn }), { ok: 200 });
    assert.equal(f.calls(), 4);
  });
  it('gives up after the last try with the last error', async () => {
    const f = scripted(502);
    await assert.rejects(getJson('https://x.test/a', {}, { ...fast, fetchFn: f.fetchFn }), /x\.test: HTTP 502/);
    assert.equal(f.calls(), 3);
  });
  it('does not retry other client errors', async () => {
    const f = scripted(404, 200);
    await assert.rejects(getJson('https://x.test/a', {}, { ...fast, fetchFn: f.fetchFn }), /HTTP 404/);
    assert.equal(f.calls(), 1);
  });
  it('a network error on every try is reported as such', async () => {
    await assert.rejects(getJson('https://x.test/a', {}, { ...fast, fetchFn: scripted('down').fetchFn }), /fetch failed/);
  });
});
