// Check the Freebie program and its trades, straight from Solana.
//
//   node --experimental-strip-types solana.ts                  the program: which token, who can move it, prizes covered
//   node --experimental-strip-types solana.ts --trade <id>     one trade: do its prices give the result it shows?
//   node --experimental-strip-types solana.ts --rpc <url>      through another RPC endpoint
//   node --experimental-strip-types solana.ts --json           the same as JSON
//
// Exits 1 if a check fails, 2 if the program or the trade is not on chain.
import { getJson } from './src/net.ts';
import { type Accounts, checkProgram, checkTrade, type Finding, PROGRAM, readTrade, tradeAddress, VOID_REASONS } from './src/solana.ts';
import { e8ToDecimal } from './src/price.ts';

const arg = (name: string) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : undefined; };
const url = arg('--rpc') ?? 'https://api.mainnet-beta.solana.com', json = process.argv.includes('--json'), id = arg('--trade');
if (process.argv.includes('--trade') && !id) throw new Error('--trade needs a trade id');

type Raw = { owner: string; executable: boolean; data: [string, string] };
const accounts: Accounts = async (addresses) => {
  const r = await getJson<{ result?: { value: (Raw | null)[] }; error?: { message: string } }>(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'getMultipleAccounts', params: [addresses, { encoding: 'base64', commitment: 'finalized' }] }),
  });
  if (!r.result) throw new Error(`Solana: ${r.error?.message ?? 'no result'}`);
  return r.result.value.map((a) => a && { owner: a.owner, executable: a.executable, data: new Uint8Array(Buffer.from(a.data[0], 'base64')) });
};

function finish(title: string, findings: Finding[], more: object): never {
  const ok = findings.every((f) => f.ok);
  if (json) console.log(JSON.stringify({ ok, findings, ...more }, (_, v) => (typeof v === 'bigint' ? v.toString() : v), 2));
  else {
    console.log(title);
    for (const f of findings) console.log(`${f.ok ? 'OK  ' : 'FAIL'} ${f.name.padEnd(18)} ${f.detail}`);
  }
  process.exit(ok ? 0 : 1);
}
function missing(what: string): never {
  console.log(json ? JSON.stringify({ ok: null, missing: what }) : what);
  process.exit(2);
}

if (id) {
  const address = tradeAddress(id), [account] = await accounts([address]);
  if (!account || account.owner !== PROGRAM) missing(`Trade ${id} is not on Solana (${address}).`);
  const t = readTrade(account.data), px = (v: bigint) => (v ? `$${e8ToDecimal(v)}` : 'not yet');
  const why = t.status === 'void' ? ` (${VOID_REASONS[t.voidReason] ?? `reason ${t.voidReason}`})` : '';
  finish(`${t.asset} ${t.direction}: ${t.status}${why}. Entry ${px(t.entryPrice)}, exit ${px(t.exitPrice)}\nhttps://explorer.solana.com/address/${address}\n`, checkTrade(t), { address, trade: t });
} else {
  const r = await checkProgram(accounts);
  if (!r.deployed) missing(`The program ${PROGRAM} is not on Solana mainnet yet.`);
  finish(`Program ${PROGRAM}\n`, r.findings, { config: r.config });
}
