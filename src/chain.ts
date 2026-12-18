// Checks of where Freebie Finance payments happen, read from the chain itself: the network is Robinhood Chain, the
// token is USDG with 6 decimals and is not paused, and the treasury is not frozen by the issuer.

export const CHAIN_ID = 4663;
export const USDG = '0x5fc5360D0400a0Fd4f2af552ADD042D716F1d168';
export const TREASURY = '0xD3454c90CD0e31460d02A972990b25326b31B20e';
export const EXPLORER = 'https://robinhoodchain.blockscout.com';

/** A JSON-RPC call: method and params in, the `result` field out. */
export type Rpc = (method: string, params: unknown[]) => Promise<string>;

const word = (address: string) => address.toLowerCase().replace(/^0x/, '').padStart(64, '0');
const call = (rpc: Rpc, data: string) => rpc('eth_call', [{ to: USDG, data }, 'latest']);

/** An ABI-encoded `string` return value. */
export function decodeString(hex: string): string {
  const h = hex.replace(/^0x/, '');
  const offset = Number(BigInt('0x' + h.slice(0, 64))) * 2;
  const length = Number(BigInt('0x' + h.slice(offset, offset + 64))) * 2;
  return Buffer.from(h.slice(offset + 64, offset + 64 + length), 'hex').toString('utf8');
}

/** An integer amount in a token's smallest unit as a decimal string, never through floating point. */
export function units(amount: bigint, decimals: number): string {
  const s = amount.toString().padStart(decimals + 1, '0');
  const whole = s.slice(0, s.length - decimals), frac = s.slice(s.length - decimals).replace(/0+$/, '');
  return frac ? `${whole}.${frac}` : whole;
}

export type ChainCheck = { name: string; ok: boolean; detail: string };
export type ChainReport = { ok: boolean; checks: ChainCheck[]; treasury: { usdg: string; eth: string } };

export async function checkChain(rpc: Rpc): Promise<ChainReport> {
  const chainId = Number(BigInt(await rpc('eth_chainId', [])));
  const checks: ChainCheck[] = [{ name: 'network', ok: chainId === CHAIN_ID, detail: `chain id ${chainId}${chainId === CHAIN_ID ? ' (Robinhood Chain)' : `, expected ${CHAIN_ID}`}` }];
  if (chainId !== CHAIN_ID) return { ok: false, checks, treasury: { usdg: '?', eth: '?' } };
  const [symbol, decimals, paused, frozen, balance, eth] = await Promise.all([
    call(rpc, '0x95d89b41').then(decodeString),
    call(rpc, '0x313ce567').then((x) => Number(BigInt(x))),
    call(rpc, '0x5c975abb').then((x) => BigInt(x) !== 0n),
    call(rpc, '0xe5839836' + word(TREASURY)).then((x) => BigInt(x) !== 0n),
    call(rpc, '0x70a08231' + word(TREASURY)).then((x) => BigInt(x)),
    rpc('eth_getBalance', [TREASURY, 'latest']).then((x) => BigInt(x)),
  ]);
  checks.push(
    { name: 'token', ok: symbol === 'USDG' && decimals === 6, detail: `${symbol}, ${decimals} decimals` },
    { name: 'token not paused', ok: !paused, detail: paused ? 'the issuer has paused USDG transfers' : 'transfers are open' },
    { name: 'treasury not frozen', ok: !frozen, detail: frozen ? 'the issuer has frozen the treasury' : 'the treasury can send and receive USDG' },
  );
  return { ok: checks.every((c) => c.ok), checks, treasury: { usdg: units(balance, decimals), eth: units(eth, 18) } };
}
