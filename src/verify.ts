// Rechecks one published Freebie Mode result. Two questions, answered separately:
//   1. Does the published result follow from the published prices and threshold? Exact: the same bigint code the
//      server settles with (./math.ts). Any disagreement is a real mismatch.
//   2. Are the published prices real? They come from Pyth. This compares each one with a second, unrelated source:
//      Hyperliquid's public 1-minute trade candles around that moment. Two honest sources sit a few basis points
//      apart, so a price within TOLERANCE_BPS of the candles is "consistent with the market"; the actual gap is
//      always reported. `solana.ts --trade <id>` reads the exact prices from the trade's own account.
import { isWin, priceMove, type Direction } from './math.ts';
import { pxToE8 } from './price.ts';

export const TOLERANCE_BPS = 25;

export type PublishedResult = {
  id: string; asset: string; direction: Direction; result: 'won' | 'lost' | 'void'; winThresholdBps: number;
  entryPx: string; entryAt: string; exitPx: string | null; exitAt: string | null;
};
export type Candle = { t: number; T: number; h: string; l: string };
export type PriceCheck = { at: string; px: string; low: string; high: string; gapBps: number; ok: boolean };
export type Check = { id: string; expected: 'won' | 'lost' | null; resultOk: boolean; entry: PriceCheck | null; exit: PriceCheck | null; verdict: Verdict };
/** ok: result and prices check out. fail: they do not. unchecked: the result follows, but a price had no market data to compare with. */
export type Verdict = 'ok' | 'fail' | 'unchecked';

/** Hyperliquid's coin name for a Freebie asset: core perps by symbol, the stock and gold perps on the xyz dex. */
export const coinOf = (asset: string) => (['BTC', 'ETH', 'SOL'].includes(asset) ? asset : `xyz:${asset}`);

/** verify.ts --asset: keeps one asset's results, any case ("btc" is BTC). No asset keeps them all. */
export const ofAsset = (asset?: string) => (r: PublishedResult) => !asset || r.asset === asset.toUpperCase();

/** What the result must be, from the published prices alone. null for a void (no price outcome to check). */
export function expectedResult(r: PublishedResult): 'won' | 'lost' | null {
  if (r.result === 'void' || r.exitPx === null) return null;
  const entry = pxToE8(r.entryPx), exit = pxToE8(r.exitPx);
  if (entry === null || exit === null) throw new Error(`trade ${r.id}: unreadable price`);
  return isWin(priceMove(r.direction, entry, exit), entry, r.winThresholdBps) ? 'won' : 'lost';
}

/** The published price against the candles of its minute and the minutes either side: gap 0 inside the range. */
export function priceCheck(at: string, px: string, candles: Candle[]): PriceCheck | null {
  const ms = Date.parse(at), p = Number(px);
  const near = candles.filter((c) => c.T >= ms - 60_000 && c.t <= ms + 60_000);
  if (!near.length) return null;
  const low = Math.min(...near.map((c) => Number(c.l))), high = Math.max(...near.map((c) => Number(c.h)));
  const gap = p < low ? (low - p) / p : p > high ? (p - high) / p : 0;
  const gapBps = Math.round(gap * 1e5) / 10;
  return { at, px, low: String(low), high: String(high), gapBps, ok: gapBps <= TOLERANCE_BPS };
}

export type Report = { checked: number; ok: number; fail: number; unchecked: number; toleranceBps: number; results: (Check & { asset: string; direction: Direction; published: PublishedResult['result'] })[] };

/** The machine-readable form of a run (verify.ts --json): totals, then each result with its checks. */
export function report(checked: { r: PublishedResult; c: Check }[]): Report {
  const n = (v: Verdict) => checked.filter((x) => x.c.verdict === v).length;
  return {
    checked: checked.length, ok: n('ok'), fail: n('fail'), unchecked: n('unchecked'), toleranceBps: TOLERANCE_BPS,
    results: checked.map(({ r, c }) => ({ ...c, asset: r.asset, direction: r.direction, published: r.result })),
  };
}

export function check(r: PublishedResult, entryCandles: Candle[], exitCandles: Candle[]): Check {
  const expected = expectedResult(r);
  const resultOk = expected === null || expected === r.result;
  const entry = priceCheck(r.entryAt, r.entryPx, entryCandles);
  const exit = r.exitPx && r.exitAt ? priceCheck(r.exitAt, r.exitPx, exitCandles) : null;
  // a won or lost result needs both prices compared with the market; a void only has its entry price, if any
  const verdict: Verdict = !resultOk || entry?.ok === false || exit?.ok === false ? 'fail' : expected !== null && (!entry || !exit) ? 'unchecked' : 'ok';
  return { id: r.id, expected, resultOk, entry, exit, verdict };
}
