// Prices as the server handles them: decimal strings ↔ integers in units of 1e-8 ("e8"), never floating point.

/** `^\d{1,12}(\.\d{1,8})?$` → integer × 10^8 + fraction right-padded to 8 digits. Zero or no match = null. */
export function pxToE8(s: unknown): bigint | null {
  if (typeof s !== 'string') return null;
  const m = /^(\d{1,12})(?:\.(\d{1,8}))?$/.exec(s);
  if (!m) return null;
  const v = BigInt(m[1]!) * 100_000_000n + BigInt((m[2] ?? '').padEnd(8, '0'));
  return v > 0n ? v : null;
}

/** e8 integer → decimal string, trailing zeros trimmed (5000000000000n → "50000"). */
export function e8ToDecimal(v: bigint): string {
  const s = v.toString().padStart(9, '0');
  const frac = s.slice(-8).replace(/0+$/, '');
  return `${s.slice(0, -8)}${frac ? `.${frac}` : ''}`;
}
