# How A Result Is Decided

This is how the Solana program does it. Until the move is finished, results are decided as described in the
[main README](../README.md#how-a-result-is-decided-today).

## Which price counts

<img src="../assets/price.svg" alt="Only the first price published after the deciding moment is accepted." width="100%">

Prices come from [Pyth](https://pyth.network). Every Pyth price is signed, and carries the time it was published and the
time of the price before it. For a given moment the program accepts a price only if

```
publish_time >= moment   and   prev_publish_time < moment
```

Only one price fits, so nobody can pick a good one, and it can be brought late without changing the result.

A trade starts five seconds **after** it is opened. When we open it, its entry price does not exist yet, for us or for
anyone else.

### Reading from the chain

Pyth also publishes prices on Solana itself, but not every second. A rule can allow such a price to be a few seconds late
(`max_price_lag`). It is part of the public rule, the program never allows more than 30, and with it at zero only the
first price counts.

We plan to start with **20 seconds**. That is a compromise: within those seconds more than one signed price fits, and
whoever brings one first decides which is used. That can be us, you or a stranger. Nobody can bring an older, a later or
a made-up price. Our server brings the first one it sees, normally within seconds.

Why not less: over 7 to 13 hours on 28 December 2026, the BTC and SOL accounts changed about every 5 seconds and never
took longer than 7. A price has to be used before the next one replaces it, and 20 seconds leaves room for a second and
a third try. If none arrives in time, the trade is void.

## Who won

With prices in whole units of 10⁻⁸ dollars:

```
moved = exit - entry      for "up"
moved = entry - exit      for "down"
won   = moved > 0   and   moved * 10000 >= threshold_bps * entry
```

No move at all is a loss. There are no fractions and no rounding in this step.

The same formula exists in [Rust](../programs/freebie/src/math.rs) and in [TypeScript](../src/math.ts). Both are tested
against the same list of cases, [`fixtures/results.json`](../fixtures/results.json).

## Check a trade yourself

Every trade stays on Solana with its rule, both prices, their times and the result. This reads it there and does the
math again, without asking our server:

```sh
node --experimental-strip-types solana.ts --trade <id>   # one trade, by its id in the app
node --experimental-strip-types solana.ts                # the program: its token, who can move it, prizes covered
```

Until the program is on mainnet, both say so and exit with code 2.

## What a win pays

The purchase amount, up to the limit set aside when the trade opened. It can be less if part of the purchase was
returned. It is never more.
