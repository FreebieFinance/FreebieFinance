// The Solana program and the server must agree on who won. programs/freebie/src/math.rs runs the same cases.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { isWin, priceMove, type Direction } from '../src/math.ts';

type Case = { name: string; direction: Direction; entry: string; exit: string; thresholdBps: number; won: boolean };
const cases: Case[] = JSON.parse(readFileSync(new URL('../fixtures/results.json', import.meta.url), 'utf8'));

for (const c of cases) {
  test(`shared case: ${c.name}`, () => {
    const entry = BigInt(c.entry);
    assert.equal(isWin(priceMove(c.direction, entry, BigInt(c.exit)), entry, c.thresholdBps), c.won);
  });
}
