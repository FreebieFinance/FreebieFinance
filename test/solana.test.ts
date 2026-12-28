import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { type Accounts, checkProgram, checkTrade, decode58, encode58, PROGRAM, programAddress, readConfig, readTrade, tradeAddress, USDC } from '../src/solana.ts';

const saved = JSON.parse(readFileSync(new URL('../fixtures/solana.json', import.meta.url), 'utf8'));
const bytes = (b64: string) => new Uint8Array(Buffer.from(b64, 'base64'));
const trade = (name: string) => readTrade(bytes(saved.trades[name].data));
const failed = (t: ReturnType<typeof trade>) => checkTrade(t).filter((f) => !f.ok).map((f) => f.name);

describe('addresses', () => {
  it('match the ones Solana\'s own library derives', () => {
    assert.equal(programAddress(Buffer.from('config')), '5ykUeWFpFoZtiQvy59ttc87fa1MSGDZT114q5NxF1Wmc');
    assert.equal(programAddress(Buffer.from('orders')), 'F6tJd33JtKPjFikKTUHEAKtK2uTPGqyVvGjj4YcEzKkA');
    assert.equal(programAddress(Buffer.from('prizes')), '8jL4khcLMHMxZUzixB222ieYPrp8B5hyGjWY4gKJBtXK');
    for (const [id, address] of Object.entries({
      '11111111-2222-4333-8444-555555555555': '6GEZ9UPRidBf7uoEGJ9uTjdptWPkGV8BhJ5VTiBa3anf',
      'a3f1c2d4-0b1e-4c5d-9e8f-001122334455': 'FfNjf1hveTMdFDXQA8ay7vmg4LJxKE938L5pmjZ1PeQa',
      'ffffffff-ffff-4fff-bfff-ffffffffffff': '6DzZT8fxehhe6VBSDZZgkM2SEeqp6eTsd5n7yCSLsAHg',
      '00000000-0000-4000-8000-000000000000': 'GZN6HneGLKBhEKUkQVbsam7NBaV4AAgbHzj8Twkc5Qbg',
      '5b0c9a0e-7d0f-4a55-8f34-9a1b2c3d4e5f': '9PhjQwdU75bzBv7ZtRKBAhUDZ5YSUQLRj8Wf98fPqDPW',
    })) assert.equal(tradeAddress(id), address);
  });
  it('base58 round trip, leading zeros included; junk is refused', () => {
    assert.equal(encode58(decode58(USDC)), USDC);
    assert.equal(encode58(new Uint8Array(32)), '1'.repeat(32));
    assert.throws(() => decode58('0OIl'), /not a Solana address/);
    assert.throws(() => tradeAddress('not-an-id'), /not a trade id/);
  });
});

describe('trades written by the compiled program', () => {
  for (const [name, status] of [['won', 'won'], ['paid', 'paid'], ['lost', 'lost'], ['running', 'open'], ['void', 'void']]) {
    it(`${name}: every check passes`, () => {
      const t = trade(name!);
      assert.equal(t.status, status);
      assert.deepEqual(failed(t), []);
    });
  }
  it('a paid win shows both prices and what was paid', () => {
    const t = trade('paid');
    assert.deepEqual([t.asset, t.direction, t.entryPrice, t.exitPrice, t.paid], ['BTC', 'up', 5_000_000_000_000n, 5_010_000_000_000n, 4_800_000n]);
  });
  it('notices a wrong result, an early price, a payout above the limit and a loss that was paid', () => {
    assert.deepEqual(failed({ ...trade('lost'), status: 'won' }), ['result']);
    assert.deepEqual(failed({ ...trade('won'), status: 'lost' }), ['result']);
    assert.deepEqual(failed({ ...trade('won'), exitPrice: 0n }), ['result']);
    assert.deepEqual(failed({ ...trade('won'), entryTime: trade('won').startsAt - 1 }), ['entry price']);
    assert.deepEqual(failed({ ...trade('won'), exitTime: trade('won').endsAt - 1 }), ['exit price']);
    assert.deepEqual(failed({ ...trade('won'), endsAt: trade('won').endsAt + 1, exitTime: trade('won').endsAt + 1 }), ['window']);
    assert.deepEqual(failed({ ...trade('paid'), paid: trade('paid').maxPayout + 1n }), ['payout']);
    assert.deepEqual(failed({ ...trade('lost'), paid: 1n }), ['payout']);
  });
  it('refuses another kind of account', () => {
    assert.throws(() => readTrade(bytes(saved.accounts.config.data)), /not a Trade account/);
    assert.throws(() => readConfig(bytes(saved.trades.won.data)), /not a Config account/);
  });
});

describe('the program', () => {
  const chain = (change: Record<string, unknown> = {}): Accounts => async (addresses) => addresses.map((a) => {
    if (a in change) return change[a] as never;
    if (a === PROGRAM) return { owner: 'loader', executable: true, data: new Uint8Array() };
    const hit = Object.values(saved.accounts as Record<string, { address: string; data: string }>).find((x) => x.address === a);
    return hit ? { owner: PROGRAM, executable: false, data: bytes(hit.data) } : null;
  });
  const { prizes, config } = saved.accounts;
  const edit = (data: string, at: number, value: Uint8Array) => { const b = bytes(data); b.set(value, at); return { owner: PROGRAM, executable: false, data: b }; };

  it('passes on a healthy copy', async () => {
    const r = await checkProgram(chain());
    assert.equal(r.deployed, true);
    assert.deepEqual(r.findings.filter((f) => !f.ok), []);
  });
  it('says so while it is not on chain, or not set up', async () => {
    assert.equal((await checkProgram(chain({ [PROGRAM]: null }))).deployed, false);
    assert.equal((await checkProgram(chain({ [config.address]: null }))).findings[0]!.ok, false);
    assert.equal((await checkProgram(chain({ [config.address]: { owner: USDC, executable: false, data: bytes(config.data) } }))).findings[0]!.ok, false);
  });
  it('notices another token, another owner of the money, and prizes that are not covered', async () => {
    const bad = async (change: Record<string, unknown>) => (await checkProgram(chain(change))).findings.filter((f) => !f.ok).map((f) => f.name);
    assert.deepEqual(await bad({ [prizes.address]: edit(prizes.data, 0, decode58(PROGRAM)) }), ['USDC']);
    assert.deepEqual(await bad({ [prizes.address]: edit(prizes.data, 32, decode58(USDC)) }), ['only the program']);
    assert.deepEqual(await bad({ [prizes.address]: edit(prizes.data, 64, new Uint8Array(8)), [config.address]: edit(config.data, 248, Uint8Array.of(1)) }), ['prizes covered']);
  });
});
