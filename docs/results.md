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

**Reading from the chain.** Pyth also publishes prices on Solana itself, but not every second. A rule can allow such a
price to be up to a set number of seconds late (`max_price_lag`, never more than 60). It is part of the public rule, and
with it at zero only the first price counts. A larger value leaves room for more than one price to fit, so it should
stay as small as those feeds allow.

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

## What a win pays

The purchase amount, up to the limit set aside when the trade opened. It can be less if part of the purchase was
returned. It is never more.
