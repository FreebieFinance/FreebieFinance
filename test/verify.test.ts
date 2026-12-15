import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { e8ToDecimal, pxToE8 } from '../src/price.ts';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { check, coinOf, expectedResult, ofAsset, priceCheck, report, type PublishedResult } from '../src/verify.ts';

const base: PublishedResult = { id: 't1', asset: 'BTC', direction: 'up', result: 'won', winThresholdBps: 0, entryPx: '97000', entryAt: '2026-12-13T12:00:30.000Z', exitPx: '97010.5', exitAt: '2026-12-13T13:00:30.000Z' };
const minute = (iso: string, l: string, h: string) => { const t = Math.floor(Date.parse(iso) / 60_000) * 60_000; return { t, T: t + 59_999, l, h }; };

describe('prices', () => {
  it('decimal ↔ e8, no floats; bad input is null', () => {
    assert.equal(pxToE8('97010.5'), 9_701_050_000_000n);
    assert.equal(e8ToDecimal(9_701_050_000_000n), '97010.5');
    assert.equal(pxToE8('0'), null);
    assert.equal(pxToE8('1e5'), null);
    assert.equal(pxToE8('1.123456789'), null);
  });
});

describe('expectedResult', () => {
  it('up wins on any rise at threshold 0, loses on no move', () => {
    assert.equal(expectedResult(base), 'won');
    assert.equal(expectedResult({ ...base, exitPx: '97000' }), 'lost');
    assert.equal(expectedResult({ ...base, direction: 'down' }), 'lost');
  });
  it('a threshold must be met: 10 bps of 97000 is 97', () => {
    assert.equal(expectedResult({ ...base, winThresholdBps: 10, exitPx: '97097' }), 'won');
    assert.equal(expectedResult({ ...base, winThresholdBps: 10, exitPx: '97096.99999999' }), 'lost');
  });
  it('void has no price outcome', () => {
    assert.equal(expectedResult({ ...base, result: 'void', exitPx: null, exitAt: null }), null);
  });
});

describe('check', () => {
  const entry = [minute(base.entryAt, '96990', '97005')], exit = [minute(base.exitAt!, '97000', '97020')];
  it('a result that follows from its prices, both prices inside the candles', () => {
    const c = check(base, entry, exit);
    assert.equal(c.resultOk, true);
    assert.deepEqual([c.entry!.gapBps, c.entry!.ok, c.exit!.gapBps, c.exit!.ok], [0, true, 0, true]);
  });
  it('a published win the prices do not support is a mismatch', () => {
    assert.equal(check({ ...base, exitPx: '96999' }, entry, exit).resultOk, false);
  });
  it('a price far from the market fails; a few bps off (oracle vs trades) passes', () => {
    assert.equal(priceCheck(base.entryAt, '97500', entry)!.ok, false); // ~50 bps above the high
    const near = priceCheck(base.entryAt, '97040', entry)!; // ~3.6 bps above the high
    assert.equal(near.ok, true);
    assert.ok(near.gapBps > 3 && near.gapBps < 4, String(near.gapBps));
  });
  it('no candles near the time: no price check, not a pass', () => {
    assert.equal(priceCheck(base.entryAt, '97000', [minute('2026-12-13T15:00:00Z', '1', '2')]), null);
  });
  it('verdict: ok, fail, or unchecked when a won/lost price has no market data', () => {
    assert.equal(check(base, entry, exit).verdict, 'ok');
    assert.equal(check({ ...base, exitPx: '96999' }, entry, exit).verdict, 'fail');
    assert.equal(check(base, entry, []).verdict, 'unchecked');
    assert.equal(check(base, [], exit).verdict, 'unchecked');
    assert.equal(check({ ...base, entryPx: '97500' }, entry, []).verdict, 'fail'); // a failed price outranks a missing one
    const voided = { ...base, result: 'void' as const, exitPx: null, exitAt: null };
    assert.equal(check(voided, [], []).verdict, 'ok');
    assert.equal(check({ ...voided, entryPx: '97500' }, entry, []).verdict, 'fail');
  });
  it('--asset keeps one asset, any case; no asset keeps all', () => {
    const eth = { ...base, id: 't2', asset: 'ETH' };
    assert.deepEqual([base, eth].filter(ofAsset('eth')).map((r) => r.id), ['t2']);
    assert.deepEqual([base, eth].filter(ofAsset('BTC')).map((r) => r.id), ['t1']);
    assert.equal([base, eth].filter(ofAsset()).length, 2);
  });
  it('coin names', () => {
    assert.equal(coinOf('ETH'), 'ETH');
    assert.equal(coinOf('NVDA'), 'xyz:NVDA');
  });
});

describe('report (--json)', () => {
  it('totals each verdict and keeps every check with the published result', () => {
    const good = check(base, [minute(base.entryAt, '96990', '97005')], [minute(base.exitAt!, '97000', '97020')]);
    const wrong = { ...base, id: 't2', result: 'lost' as const };
    const noData = { ...base, id: 't3' };
    const r = report([
      { r: base, c: good },
      { r: wrong, c: check(wrong, [minute(base.entryAt, '96990', '97005')], [minute(base.exitAt!, '97000', '97020')]) },
      { r: noData, c: check(noData, [], []) },
    ]);
    assert.deepEqual([r.checked, r.ok, r.fail, r.unchecked, r.toleranceBps], [3, 1, 1, 1, 25]);
    assert.deepEqual(r.results.map((x) => [x.id, x.verdict, x.published, x.expected]), [['t1', 'ok', 'won', 'won'], ['t2', 'fail', 'lost', 'won'], ['t3', 'unchecked', 'won', 'won']]);
    assert.equal(r.results[0]!.entry!.gapBps, 0);
    assert.equal(JSON.parse(JSON.stringify(r)).checked, 3);
  });
});

describe('verify.ts --asset', () => {
  it('filters a saved log before any price is fetched', () => {
    const file = join(mkdtempSync(join(tmpdir(), 'freebie-')), 'log.json');
    writeFileSync(file, JSON.stringify({ results: [base, { ...base, id: 't2', asset: 'ETH' }] }));
    const run = (...args: string[]) => execFileSync(process.execPath, ['--experimental-strip-types', 'verify.ts', '--file', file, ...args], { encoding: 'utf8' });
    assert.equal(JSON.parse(run('--asset', 'sol', '--json')).checked, 0);
    assert.match(run('--asset', 'sol'), /No settled SOL trades in the log\./);
  });
});
