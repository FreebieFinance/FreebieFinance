import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkChain, decodeString, units, type Rpc } from '../src/chain.ts';

const uint = (n: bigint | number) => '0x' + BigInt(n).toString(16).padStart(64, '0');
const USDG_STRING = '0x' + uint(32).slice(2) + uint(4).slice(2) + Buffer.from('USDG').toString('hex').padEnd(64, '0');

function fakeRpc(over: Partial<Record<string, string>> = {}): Rpc {
  const answers: Record<string, string> = {
    chainId: '0x1237', '0x95d89b41': USDG_STRING, '0x313ce567': uint(6), '0x5c975abb': uint(0),
    '0xe5839836': uint(0), '0x70a08231': uint(12_345_000n), balance: '0x' + (2_117_000_000_000_000n).toString(16), ...over,
  };
  return async (method, params) => {
    if (method === 'eth_chainId') return answers.chainId!;
    if (method === 'eth_getBalance') return answers.balance!;
    const data = (params[0] as { data: string }).data;
    return answers[data.slice(0, 10)]!;
  };
}

test('decodeString reads an ABI string', () => {
  assert.equal(decodeString(USDG_STRING), 'USDG');
});

test('units never loses precision', () => {
  assert.equal(units(12_345_000n, 6), '12.345');
  assert.equal(units(0n, 6), '0');
  assert.equal(units(5n, 6), '0.000005');
  assert.equal(units(2_117_000_000_000_000n, 18), '0.002117');
  assert.equal(units(123_456_789_012_345_678_901n, 18), '123.456789012345678901');
});

test('Robinhood Chain, USDG, open transfers and an unfrozen treasury pass', async () => {
  const r = await checkChain(fakeRpc());
  assert.equal(r.ok, true);
  assert.deepEqual(r.treasury, { usdg: '12.345', eth: '0.002117' });
});

test('the wrong network fails before reading anything else', async () => {
  const r = await checkChain(fakeRpc({ chainId: '0x1' }));
  assert.equal(r.ok, false);
  assert.equal(r.checks.length, 1);
  assert.match(r.checks[0]!.detail, /expected 4663/);
});

test('a paused token, a frozen treasury or the wrong decimals fail', async () => {
  for (const over of [{ '0x5c975abb': uint(1) }, { '0xe5839836': uint(1) }, { '0x313ce567': uint(18) }]) {
    const r = await checkChain(fakeRpc(over));
    assert.equal(r.ok, false, JSON.stringify(over));
    assert.equal(r.checks.filter((c) => !c.ok).length, 1);
  }
});
