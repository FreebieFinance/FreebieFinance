// The Freebie Mode payoff: the same file the Freebie Finance server settles every trade with, unchanged.
// Pure and bigint only.
//
// Rounding: every division floors on non-negative operands, so rounding never pays more than the formula; a scaled win
// that floors to 0 cents is a loss. A zero move is a loss.

export type Direction = 'up' | 'down';
export type PayoutMode = 'fixed_refund' | 'scaled_pnl';

/** d = dir × (exit − entry), in e8 price units. Positive = the user's side moved their way. */
export function priceMove(direction: Direction, entryPxE8: bigint, exitPxE8: bigint): bigint {
  return (direction === 'up' ? 1n : -1n) * (exitPxE8 - entryPxE8);
}

/** win = d > 0 and d × 10000 ≥ win_threshold_bps × entry. */
export function isWin(d: bigint, entryPxE8: bigint, winThresholdBps: number): boolean {
  return d > 0n && d * 10_000n >= BigInt(winThresholdBps) * entryPxE8;
}

/** The most a position can pay, taken from the budgets at open. */
export function reservedCents(mode: PayoutMode, basisCents: bigint, maxRefundCents: bigint): bigint {
  return mode === 'fixed_refund' ? (basisCents < maxRefundCents ? basisCents : maxRefundCents) : maxRefundCents;
}

const min = (a: bigint, b: bigint) => (a < b ? a : b);

/**
 * eb = min(basis, coalesce(cleared, basis)) − Σ counting linked rows. A linked row with a null amount is a FULL
 * reversal: eb = 0. A higher cleared amount (a tip) never raises the basis.
 */
export function effectiveBasis(basisCents: bigint, clearedCents: bigint | null, linkedCents: bigint, linkedHasNull: boolean): bigint {
  if (linkedHasNull) return 0n;
  return min(basisCents, clearedCents ?? basisCents) - linkedCents;
}

export type Snapshot = {
  payoutMode: PayoutMode;
  stakeBps: number;
  leverage: number;
  maxRefundCents: bigint;
  reservedCents: bigint;
  entryPxE8: bigint;
};

/** "Pay now" (§5.6 B). 0 = lost. eb ≤ 0 or d ≤ 0 pays nothing (the caller voids / loses first). */
export function payoutCents(p: Snapshot, eb: bigint, d: bigint): bigint {
  if (eb <= 0n || d <= 0n) return 0n;
  let pay: bigint;
  if (p.payoutMode === 'fixed_refund') {
    pay = min(eb, p.maxRefundCents);
  } else {
    const stake = (eb * BigInt(p.stakeBps)) / 10_000n;
    const pnl = (stake * BigInt(p.leverage) * d) / p.entryPxE8;
    pay = min(pnl, p.maxRefundCents);
  }
  return min(pay, p.reservedCents);
}

/** Display only: dir × (exit − entry) × 10000 / entry, truncated toward zero (bigint division truncates). */
export function moveBps(direction: Direction, entryPxE8: bigint, exitPxE8: bigint): bigint {
  return (priceMove(direction, entryPxE8, exitPxE8) * 10_000n) / entryPxE8;
}
