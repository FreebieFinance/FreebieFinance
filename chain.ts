// Check where Freebie Finance payments happen, straight from Robinhood Chain.
//
//   node --experimental-strip-types chain.ts               through Robinhood Chain's public RPC
//   node --experimental-strip-types chain.ts --rpc <url>   through another RPC endpoint
//   node --experimental-strip-types chain.ts --json        the same checks as JSON
//
// Exits 1 if the network, the token or the treasury is not what the app pays to.
import { getJson } from './src/net.ts';
import { checkChain, EXPLORER, TREASURY, USDG } from './src/chain.ts';

const i = process.argv.indexOf('--rpc');
const url = i > 0 ? process.argv[i + 1]! : 'https://rpc.mainnet.chain.robinhood.com';
let id = 0;
const report = await checkChain(async (method, params) => {
  const r = await getJson<{ result?: string; error?: { message: string } }>(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: ++id, method, params }),
  });
  if (r.result === undefined) throw new Error(`${method}: ${r.error?.message ?? 'no result'}`);
  return r.result;
});

if (process.argv.includes('--json')) console.log(JSON.stringify({ usdg: USDG, treasuryAddress: TREASURY, ...report }, null, 2));
else {
  for (const c of report.checks) console.log(`${c.ok ? 'OK  ' : 'FAIL'} ${c.name.padEnd(20)} ${c.detail}`);
  console.log(`\nTreasury ${TREASURY} holds ${report.treasury.usdg} USDG and ${report.treasury.eth} ETH for network fees.`);
  console.log(`${EXPLORER}/address/${TREASURY}`);
}
process.exit(report.ok ? 0 : 1);
