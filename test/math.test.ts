import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { effectiveBasis, isWin, moveBps, payoutCents, priceMove, reservedCents, type Snapshot } from '../src/math.ts';

const E8 = 100_000_000n;
const fixed: Snapshot = { payoutMode: 'fixed_refund', stakeBps: 10_000, leverage: 1, maxRefundCents: 10_000n, reservedCents: 10_000n, entryPxE8: 50_000n * E8 };
const scaled: Snapshot = { ...fixed, payoutMode: 'scaled_pnl', stakeBps: 5_000, leverage: 10 };

describe('priceMove / isWin', () => {
  it('both directions', () => {
    assert.equal(priceMove('up', 100n, 110n), 10n);
    assert.equal(priceMove('down', 100n, 110n), -10n);
    assert.equal(priceMove('down', 110n, 100n), 10n);
  });
  it('a zero move is a loss, even at threshold 0', () => {
    assert.equal(isWin(0n, 50_000n * E8, 0), false);
    assert.equal(isWin(1n, 50_000n * E8, 0), true);
  });
  it('threshold edge: d × 1e4 ≥ bps × entry', () => {
    const entry = 50_000n * E8; // 10 bps = 50.00000000
    assert.equal(isWin(50n * E8, entry, 10), true);
    assert.equal(isWin(50n * E8 - 1n, entry, 10), false);
  });
});

describe('reservedCents', () => {
  it('fixed_refund: min(basis, max); scaled_pnl: max whatever the size', () => {
    assert.equal(reservedCents('fixed_refund', 480n, 10_000n), 480n);
    assert.equal(reservedCents('fixed_refund', 20_000n, 10_000n), 10_000n);
    assert.equal(reservedCents('scaled_pnl', 480n, 700n), 700n);
  });
});

describe('effectiveBasis', () => {
  it('min(auth, cleared) − linked; null linked amount = 0; a tip never raises it', () => {
    assert.equal(effectiveBasis(10_000n, 1n, 0n, false), 1n);
    assert.equal(effectiveBasis(480n, 600n, 0n, false), 480n);
    assert.equal(effectiveBasis(1000n, null, 300n, false), 700n);
    assert.equal(effectiveBasis(1000n, null, 0n, true), 0n);
    assert.equal(effectiveBasis(1000n, null, 1200n, false), -200n);
  });
});

describe('payoutCents', () => {
  it('fixed_refund: min(eb, max), then the reservation', () => {
    assert.equal(payoutCents(fixed, 480n, 1n), 480n);
    assert.equal(payoutCents({ ...fixed, maxRefundCents: 300n }, 480n, 1n), 300n);
    assert.equal(payoutCents({ ...fixed, reservedCents: 200n }, 480n, 1n), 200n);
  });
  it('scaled_pnl: floor(floor(eb × stake / 1e4) × lev × d / entry), capped', () => {
    assert.equal(payoutCents(scaled, 10_000n, 100n * E8), 100n); // 5,000 × 10 × 100 / 50,000
    assert.equal(payoutCents(scaled, 10_000n, 99n * E8 + 99_999_999n), 99n); // floors, never rounds up
    assert.equal(payoutCents(scaled, 10_000n, 50_000n * E8), 10_000n); // capped at max_refund
    assert.equal(payoutCents({ ...scaled, stakeBps: 1, leverage: 1 }, 100n, 100n * E8), 0n); // floors to 0 → lost
  });
  it('down direction pays on its own move; a reduced basis pays less', () => {
    assert.equal(payoutCents(scaled, 5_000n, priceMove('down', 50_000n * E8, 49_900n * E8)), 50n);
  });
  it('eb ≤ 0 or d ≤ 0 pays nothing', () => {
    assert.equal(payoutCents(fixed, 0n, 1n), 0n);
    assert.equal(payoutCents(fixed, -5n, 1n), 0n);
    assert.equal(payoutCents(fixed, 480n, 0n), 0n);
  });
});

describe('moveBps', () => {
  it('truncates toward zero both ways', () => {
    assert.equal(moveBps('up', 10_000n, 10_001n), 1n);
    assert.equal(moveBps('up', 30_000n, 30_001n), 0n);
    assert.equal(moveBps('up', 30_000n, 29_999n), 0n);
    assert.equal(moveBps('down', 10_000n, 10_002n), -2n);
  });
});
