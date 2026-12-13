# Freebie Mode

The rules that decide every Freebie Mode result, and a checker anyone can run against the public results log.

Freebie Mode is an optional setting in [Freebie Finance](https://freebiefinance.com). With it on, each eligible card
purchase is paired with a tracked trade on an asset and direction the user picks (for example BTC, up). If the price
moves the user's way by the end of the trade window, the purchase is paid back to their wallet in USDC. If not,
nothing else happens: no liquidation and no debt.

This repository is here so you do not have to take our word for any of that.

## How a result is decided

1. **Entry.** When the purchase is approved, the server reads Hyperliquid's oracle price for the asset
   (`oraclePx` from Hyperliquid's public `metaAndAssetCtxs`). That is the entry price.
2. **Exit.** When the trade window ends, it reads the same price again. That is the exit price.
3. **Win or loss.** With `d = (exit − entry)` for "up", or `(entry − exit)` for "down", the trade wins when
   `d > 0` and `d × 10000 ≥ winThresholdBps × entry`. A zero move is a loss. The threshold comes from the rule
   version the trade opened under and is published with every result.
4. **Payout.** A win pays the purchase amount up to the per-purchase limit (`fixed_refund`), or an amount scaled by
   how far the price moved (`scaled_pnl`), always rounded down. See `payoutCents` in [`src/math.ts`](src/math.ts).

[`src/math.ts`](src/math.ts) is the same file the Freebie Finance server settles trades with, unchanged. Prices are
handled as integers (units of 10⁻⁸), never floating point, so the result is the same on every machine.

## Check the results yourself

You need [Node.js](https://nodejs.org) 22.6 or newer. Nothing to install.

```sh
git clone https://github.com/FreebieFinance/FreebieFinance
cd FreebieFinance
node --experimental-strip-types verify.ts              # the 20 newest results
node --experimental-strip-types verify.ts --limit 100  # more
node --experimental-strip-types verify.ts --id <id>    # one trade, by its id in the results log
```

(On Node 23.6 or newer you can drop `--experimental-strip-types`.)

For every result the checker answers two questions:

- **Does the result follow from the prices?** It recomputes win or loss from the published entry price, exit price and
  threshold with the code in `src/math.ts`. This check is exact: any disagreement is printed as `FAIL`.
- **Are the prices real?** Hyperliquid does not publish a history of its oracle price, so the checker compares each
  published price with Hyperliquid's public 1-minute trade candles for that minute and the minutes either side. The
  oracle price normally sits a few basis points (hundredths of a percent) from the trade price, so a price within
  0.25% of the candles counts as consistent with the market. The actual gap is printed for every price.

```
OK   2026-12-13T20:39:42Z BTC up → published won, prices say won
     entry 48015.0 (market 47975–47994, 4.4 bps off); exit 48016.8 (market 47980–47994, 4.7 bps off)
```

The second check shows a price was in line with the market at that moment. It cannot prove the exact figure to the
cent, because nobody outside Hyperliquid's nodes keeps that history. That is why every price is published.

The checker exits with code 1 if anything fails, so it can run on a schedule.

## The results log

`GET https://api.freebiefinance.com/api/freebie/results?limit=50` (public, no key) lists every trade whose outcome is
settled, newest first. Each entry has the asset, direction, rule version and threshold, the open, end and settle times,
and the entry and exit prices with the moment each was read. It never includes a wallet address, a merchant, a purchase
amount or a payout amount.

`result` is `won`, `lost` or `void`. A void trade was not counted, usually because the purchase was reversed or
refunded, so it has no price outcome to check. Page back with `&before=<settledAt>&beforeId=<id>` from the last entry.

## Tests

```sh
node --experimental-strip-types --test test/math.test.ts test/verify.test.ts
```

## Reporting a problem

If a result does not check out, or you find a bug in these rules, tell us at
[freebiefinance.com/support](https://freebiefinance.com/support) with the trade id.

## License

[MIT](LICENSE)
