// Reads the Freebie program's own accounts on Solana and rechecks what they say. No library: the account layouts are
// in programs/freebie/src/state.rs, and an address is a SHA-256 hash that is not a point on the ed25519 curve.
import { createHash } from 'node:crypto';
import { isWin, priceMove, type Direction } from './math.ts';

export const PROGRAM = '4NJbmSPWAypwK2ESCYsEf1tZshSpWpvtYcZSpXifsum4';
export const USDC = 'EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v';

/** Account data by address, or null where there is no account. `owner` is the program that wrote it. */
export type Accounts = (addresses: string[]) => Promise<({ owner: string; executable: boolean; data: Uint8Array } | null)[]>;

/* ---- addresses ---- */

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';

export function encode58(bytes: Uint8Array): string {
  let n = BigInt('0x' + (Buffer.from(bytes).toString('hex') || '0')), out = '';
  for (; n > 0n; n /= 58n) out = ALPHABET[Number(n % 58n)] + out;
  for (const b of bytes) { if (b) break; out = '1' + out; }
  return out;
}

export function decode58(s: string): Uint8Array {
  let n = 0n;
  for (const c of s) {
    const i = ALPHABET.indexOf(c);
    if (i < 0) throw new Error(`not a Solana address: ${s}`);
    n = n * 58n + BigInt(i);
  }
  if (n >= 1n << 256n) throw new Error(`not a Solana address: ${s}`);
  return Buffer.from(n.toString(16).padStart(64, '0'), 'hex');
}

const P = (1n << 255n) - 19n;
const pow = (b: bigint, e: bigint) => { let r = 1n; for (b %= P; e; e >>= 1n, b = (b * b) % P) if (e & 1n) r = (r * b) % P; return r; };
const D = (P - ((121665n * pow(121666n, P - 2n)) % P)) % P;

/** Whether 32 bytes are a point on ed25519: x² = (y² − 1) / (dy² + 1) must have a root. */
function onCurve(bytes: Uint8Array): boolean {
  const y = BigInt('0x' + Buffer.from(bytes).reverse().toString('hex')) & ((1n << 255n) - 1n);
  const y2 = (y * y) % P;
  const x2 = ((y2 + P - 1n) * pow(D * y2 + 1n, P - 2n)) % P;
  return x2 === 0n || pow(x2, (P - 1n) / 2n) === 1n;
}

/** The program address for these seeds, the way Solana derives it. */
export function programAddress(...seeds: Uint8Array[]): string {
  for (let bump = 255; bump >= 0; bump--) {
    const hash = createHash('sha256');
    for (const s of [...seeds, Uint8Array.of(bump), decode58(PROGRAM), Buffer.from('ProgramDerivedAddress')]) hash.update(s);
    const h = hash.digest();
    if (!onCurve(h)) return encode58(h);
  }
  throw new Error('no address for these seeds');
}

export function tradeAddress(id: string): string {
  const hex = id.replaceAll('-', '');
  if (!/^[0-9a-f]{32}$/i.test(hex)) throw new Error(`not a trade id: ${id}`);
  return programAddress(Buffer.from('trade'), Buffer.from(hex, 'hex'));
}

/* ---- accounts ---- */

function open(data: Uint8Array, name: string, length: number): DataView {
  const tag = createHash('sha256').update(`account:${name}`).digest().subarray(0, 8);
  if (data.length < length || !tag.equals(data.subarray(0, 8))) throw new Error(`that is not a ${name} account`);
  return new DataView(data.buffer, data.byteOffset, data.byteLength);
}
const pick = <T>(list: readonly T[], i: number): T => { if (i >= list.length) throw new Error('unknown value in the account'); return list[i]!; };

export type Trade = {
  asset: 'BTC' | 'ETH' | 'SOL'; direction: Direction; status: 'open' | 'won' | 'lost' | 'paid' | 'void';
  thresholdBps: number; windowSeconds: number; maxPriceLag: number; maxPayout: bigint; paid: bigint; voidReason: number;
  /** Seconds since 1970. Prices in 10^-8 dollars, 0 until recorded. */
  startsAt: number; endsAt: number; entryPrice: bigint; entryTime: number; exitPrice: bigint; exitTime: number;
};

export function readTrade(data: Uint8Array): Trade {
  const v = open(data, 'Trade', 147), n = (at: number) => v.getBigUint64(at, true), t = (at: number) => Number(v.getBigInt64(at, true));
  return {
    asset: pick(['BTC', 'ETH', 'SOL'] as const, data[56]!), direction: data[57] ? 'up' : 'down', maxPayout: n(58),
    windowSeconds: t(70), thresholdBps: v.getUint16(78, true), maxPriceLag: t(80), startsAt: t(88), endsAt: t(96),
    entryPrice: n(104), entryTime: t(112), exitPrice: n(120), exitTime: t(128),
    status: pick(['open', 'won', 'lost', 'paid', 'void'] as const, data[136]!), paid: n(137), voidReason: data[145]!,
  };
}

export type Config = { admin: string; operator: string; settlement: string; mint: string; setAside: bigint; ordersPaused: boolean; tradesPaused: boolean };

export function readConfig(data: Uint8Array): Config {
  const v = open(data, 'Config', 281), key = (at: number) => encode58(data.subarray(at, at + 32));
  return { admin: key(8), operator: key(72), settlement: key(104), mint: key(176), setAside: v.getBigUint64(248, true), ordersPaused: data[278] === 1, tradesPaused: data[279] === 1 };
}

/* ---- checks ---- */

export type Finding = { name: string; ok: boolean; detail: string };

/** What `void_trade` publishes. Codes are given by the server; the program only stores them. */
export const VOID_REASONS: Record<number, string> = {
  1: 'the purchase was returned or cancelled', 2: 'the purchase never cleared', 3: 'no price arrived in time',
  4: 'the rule changed before it opened', 9: 'other',
};

/** Does the trade's result follow from the prices written in it? Pure, so it can be checked against any copy of the account. */
export function checkTrade(t: Trade): Finding[] {
  const out: Finding[] = [];
  const time = (name: string, price: bigint, at: number, from: number) => {
    if (price) out.push({ name, ok: at >= from, detail: at >= from ? `published ${at - from} s after the deciding moment` : `published ${from - at} s too early` });
  };
  out.push({ name: 'window', ok: t.endsAt - t.startsAt === t.windowSeconds, detail: `${t.endsAt - t.startsAt} s` });
  time('entry price', t.entryPrice, t.entryTime, t.startsAt);
  time('exit price', t.exitPrice, t.exitTime, t.endsAt);
  if (t.status === 'won' || t.status === 'lost' || t.status === 'paid') {
    const priced = t.entryPrice > 0n && t.exitPrice > 0n;
    const won = priced && isWin(priceMove(t.direction, t.entryPrice, t.exitPrice), t.entryPrice, t.thresholdBps);
    out.push({ name: 'result', ok: priced && won === (t.status !== 'lost'), detail: priced ? `prices say ${won ? 'won' : 'lost'}, the program says ${t.status}` : 'decided without both prices' });
  }
  out.push({ name: 'payout', ok: t.status === 'paid' ? t.paid > 0n && t.paid <= t.maxPayout : t.paid === 0n, detail: `paid ${t.paid} of at most ${t.maxPayout}` });
  return out;
}

/** The program itself: is it there, does it take real USDC, and is every open prize covered? */
export async function checkProgram(accounts: Accounts): Promise<{ deployed: boolean; findings: Finding[]; config: Config | null }> {
  const at = { config: programAddress(Buffer.from('config')), orders: programAddress(Buffer.from('orders')), prizes: programAddress(Buffer.from('prizes')) };
  const [program, config, orders, prizes] = await accounts([PROGRAM, at.config, at.orders, at.prizes]);
  if (!program?.executable) return { deployed: false, findings: [], config: null };
  if (!config || config.owner !== PROGRAM) return { deployed: true, findings: [{ name: 'set up', ok: false, detail: 'the program has no settings yet' }], config: null };
  const c = readConfig(config.data);
  const usdc = (a: typeof orders) => {
    if (a?.data.length !== 165) throw new Error('that is not a token account');
    return { mint: encode58(a.data.subarray(0, 32)), authority: encode58(a.data.subarray(32, 64)), amount: Buffer.from(a.data).readBigUInt64LE(64) };
  };
  const o = usdc(orders), p = usdc(prizes);
  return {
    deployed: true, config: c,
    findings: [
      { name: 'USDC', ok: [c.mint, o.mint, p.mint].every((m) => m === USDC), detail: 'both accounts hold USDC from Circle' },
      { name: 'only the program', ok: [o.authority, p.authority].every((a) => a === at.config), detail: 'nobody but the program can move either account' },
      { name: 'prizes covered', ok: p.amount >= c.setAside, detail: `${p.amount} there, ${c.setAside} promised to open trades` },
    ],
  };
}
