// Recheck Freebie Mode results yourself.
//
//   node --experimental-strip-types verify.ts                 the 20 newest results from the public log
//   node --experimental-strip-types verify.ts --limit 100     more of them
//   node --experimental-strip-types verify.ts --asset SOL     one asset only (combines with --limit, --file, --json)
//   node --experimental-strip-types verify.ts --id <trade id> one trade, by its id in the results log
//   node --experimental-strip-types verify.ts --file log.json a saved copy of the log ({"results": [...]})
//   node --experimental-strip-types verify.ts --json          the same checks as JSON, for scripts and monitoring
//
// Reads https://api.freebiefinance.com/api/freebie/results and Hyperliquid's public candles, a source Freebie doesn't use. No key, no account.
// Exits 1 if any result does not follow from its prices, or any price is not consistent with the market;
// 2 if nothing failed but some price had no market data to compare with.
import { readFileSync } from 'node:fs';
import { getJson } from './src/net.ts';
import { check, coinOf, ofAsset, report, TOLERANCE_BPS, type Candle, type Check, type PublishedResult } from './src/verify.ts';

const API = 'https://api.freebiefinance.com';
const HL = 'https://api.hyperliquid.xyz/info';
const arg = (name: string) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : undefined; };
const json = process.argv.includes('--json');
const asset = arg('--asset'), keep = ofAsset(asset);

async function results(): Promise<PublishedResult[]> {
  const file = arg('--file');
  if (file) return JSON.parse(readFileSync(file, 'utf8')).results.filter(keep);
  const limit = Math.min(Number(arg('--limit') ?? 20), 100), want = arg('--id'), out: PublishedResult[] = [];
  let before = '';
  // pages of up to 100, newest first, until the limit (or the one id) is found. The log has no asset filter, so
  // --asset reads full pages and keeps that asset's results.
  while (out.length < (want ? Infinity : limit)) {
    const page = (await getJson<{ results: (PublishedResult & { settledAt: string })[] }>(`${API}/api/freebie/results?limit=${want || asset ? 100 : limit}${before}`)).results;
    if (want) { const hit = page.find((x) => x.id === want); if (hit) return [hit]; } else out.push(...page.filter(keep));
    if (page.length === 0 || (!want && out.length >= limit)) break;
    const last = page[page.length - 1]!;
    before = `&before=${encodeURIComponent(last.settledAt)}&beforeId=${last.id}`;
  }
  if (want) throw new Error(`trade ${want} is not in the results log (it may still be open)`);
  return out.slice(0, limit);
}

const cache = new Map<string, Promise<Candle[]>>();
function candles(asset: string, at: string | null): Promise<Candle[]> {
  if (!at) return Promise.resolve([]);
  const minute = Math.floor(Date.parse(at) / 60_000) * 60_000, key = `${asset}@${minute}`;
  if (!cache.has(key)) {
    cache.set(key, getJson<Candle[]>(HL, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ type: 'candleSnapshot', req: { coin: coinOf(asset), interval: '1m', startTime: minute - 60_000, endTime: minute + 120_000 } }),
    }).catch((e: Error) => {
      // still down after the retries: the price is reported as not checked (N/A), never as a pass
      console.error(`Hyperliquid candles for ${asset} at ${new Date(minute).toISOString()}: ${e.message}`);
      return [];
    }));
  }
  return cache.get(key)!;
}

const rows = await results();
if (!rows.length && !json) { console.log(asset ? `No settled ${asset.toUpperCase()} trades in the log.` : 'No settled Freebie Mode trades yet.'); process.exit(0); }
const count = { ok: 0, fail: 0, unchecked: 0 };
const LABEL = { ok: 'OK  ', fail: 'FAIL', unchecked: 'N/A ' };
const checked: { r: PublishedResult; c: Check }[] = [];
for (const r of rows) checked.push({ r, c: check(r, await candles(r.asset, r.entryAt), await candles(r.asset, r.exitAt)) });
if (json) {
  const out = report(checked);
  console.log(JSON.stringify(out, null, 2));
  process.exit(out.fail ? 1 : out.unchecked ? 2 : 0);
}
for (const { r, c } of checked) {
  const px = (p: typeof c.entry, label: string) => (p ? `${label} ${p.px} (market ${p.low}–${p.high}, ${p.gapBps === 0 ? 'inside' : `${p.gapBps} bps off`})` : `${label} ${label === 'entry' ? r.entryPx : r.exitPx} (no market data for that minute, not checked)`);
  count[c.verdict]++;
  console.log(`${LABEL[c.verdict]} ${r.entryAt.slice(0, 19)}Z ${r.asset} ${r.direction} → published ${r.result}${c.expected ? `, prices say ${c.expected}` : ' (void: no price outcome)'}`);
  console.log(`     ${px(c.entry, 'entry')}; ${r.exitPx ? px(c.exit, 'exit') : 'no exit'}  [${r.id}]`);
}
console.log(`\n${count.ok} of ${rows.length} check out${count.fail ? `, ${count.fail} fail` : ''}${count.unchecked ? `, ${count.unchecked} could not be checked (N/A)` : ''}. Prices count as consistent within ${TOLERANCE_BPS} bps of Hyperliquid's 1-minute candles.`);
process.exit(count.fail ? 1 : count.unchecked ? 2 : 0);
