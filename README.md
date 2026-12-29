<p align="center">
  <img src=".github/assets/banner.jpg" alt="Freebie Finance" width="100%">
</p>

<h1 align="center">Freebie Finance</h1>

<p align="center">
  Spend crypto in the real world like normal, or turn on <b>Freebie Mode</b> and let perps pay for your purchases.
</p>

<p align="center">
  <a href="https://freebiefinance.com"><img src="https://img.shields.io/badge/Website-0a5fd8?style=for-the-badge" alt="Website"></a>
  <a href="https://freebiefinance.com/app"><img src="https://img.shields.io/badge/App-0a5fd8?style=for-the-badge" alt="App"></a>
  <a href="docs/README.md"><img src="https://img.shields.io/badge/Docs-0a5fd8?style=for-the-badge" alt="Docs"></a>
  <a href="https://api.freebiefinance.com/api/freebie/results"><img src="https://img.shields.io/badge/Results_log-0a5fd8?style=for-the-badge" alt="Results log"></a>
  <a href="https://freebiefinance.com/support"><img src="https://img.shields.io/badge/Support-0a5fd8?style=for-the-badge" alt="Support"></a>
</p>

<p align="center">
  <a href="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/test.yml"><img alt="Tests" src="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/test.yml/badge.svg"></a>
  <a href="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/program.yml"><img alt="Program" src="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/program.yml/badge.svg"></a>
  <a href="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/live.yml"><img alt="Live check" src="https://github.com/FreebieFinance/FreebieFinance/actions/workflows/live.yml/badge.svg"></a>
  <a href="https://github.com/FreebieFinance/FreebieFinance/releases"><img alt="Version" src="https://img.shields.io/github/v/release/FreebieFinance/FreebieFinance?color=0a5fd8"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-0a5fd8"></a>
  <img alt="Rust and Anchor" src="https://img.shields.io/badge/Rust-Anchor_0.32-0a5fd8?logo=rust&logoColor=white">
  <img alt="Checkers: no dependencies" src="https://img.shields.io/badge/checkers-no_dependencies-0a5fd8">
</p>

---

This repository holds **the rules that decide every Freebie Mode result**, checkers anyone can run against our public
results log, and **the Solana program** Freebie Finance is moving to. It is here so you do not have to take our word
for it.

## Moving to Solana

Today a payment goes to a company wallet, and a server decides what happens next. On Solana a program holds the money
and applies the rules, and it follows two of them:

> **1.** A paid order is delivered or refunded. If we do neither, you take the money back yourself.
>
> **2.** A win's money is set aside before the trade starts, and Pyth's signed prices decide it, not us.

<img src="assets/order.svg" alt="You pay into the Freebie program. The order is delivered or refunded. After 72 hours you can take the money back yourself." width="100%">

<img src="assets/trade.svg" alt="A trade opens before its price exists. The first price after the start is the entry, the first after the end is the exit, and a win is paid once the purchase clears." width="100%">

> [!IMPORTANT]
> The program is built and tested, but **not on Solana mainnet yet**, and it has not been audited. Payments still run
> on Robinhood Chain, as described below. Progress is tracked in [The move to Solana](docs/solana.md).

| Read more | |
| --- | --- |
| [Architecture](docs/architecture.md) | Every account and instruction, and who can use it |
| [How a result is decided](docs/results.md) | Which price counts, and how little room there is to pick one |
| [Security model](docs/security-model.md) | What is enforced, how it is tested, and what it can't protect against |

Build and test the program. Needs [Rust](https://rustup.rs) and the
[Solana command-line tools](https://solana.com/docs/intro/installation).

```sh
scripts/build.sh                  # builds the program
cargo test -p freebie --lib       # who won: the same cases the server is tested with
(cd tests && cargo test)          # every rule, then random actions in random order
scripts/mutants.sh                # removes each safety check and expects the tests to notice (slow)
```

## What Freebie Mode is

Freebie Mode is an optional setting in the Freebie Finance app. With it on, each eligible card purchase is paired with
a tracked trade on an asset and direction you pick (for example BTC, up).

|                                   | What happens                                             |
| --------------------------------- | -------------------------------------------------------- |
| The price moves your way          | The purchase is paid back to your wallet in USDG          |
| It does not                       | Nothing else. No liquidation, no debt, no extra charge   |

## How a result is decided today

1. **Entry.** When the purchase is approved, the server reads Hyperliquid's oracle price for the asset
   (`oraclePx` from Hyperliquid's public `metaAndAssetCtxs`). That is the entry price.
2. **Exit.** When the trade window ends, it reads the same price again. That is the exit price.
3. **Win or loss.** With `d = (exit − entry)` for "up", or `(entry − exit)` for "down", the trade wins when
   `d > 0` and `d × 10000 ≥ winThresholdBps × entry`. A zero move is a loss. The threshold comes from the rule
   version the trade opened under and is published with every result.
4. **Payout.** A win pays the purchase amount up to the per-purchase limit (`fixed_refund`), or an amount scaled by
   how far the price moved (`scaled_pnl`), always rounded down. See `payoutCents` in [`src/math.ts`](src/math.ts).

> [!NOTE]
> [`src/math.ts`](src/math.ts) is the same file the Freebie Finance server settles trades with, unchanged. Prices are
> handled as integers (units of 10⁻⁸), never floating point, so the result is the same on every machine.

## Where payments happen today

Card payments and Freebie Mode payouts settle on [Robinhood Chain](https://robinhoodchain.blockscout.com), an Ethereum
layer 2, in USDG (Global Dollar, a US dollar stablecoin issued by Paxos). Network fees are paid in ETH. Freebie Mode
prices still come from Hyperliquid, which is a market data source here, not where money moves.

| | |
| --- | --- |
| Network | Robinhood Chain, chain id `4663` |
| Stablecoin | USDG, [`0x5fc5360D0400a0Fd4f2af552ADD042D716F1d168`](https://robinhoodchain.blockscout.com/token/0x5fc5360D0400a0Fd4f2af552ADD042D716F1d168), 6 decimals |
| Treasury | [`0xD3454c90CD0e31460d02A972990b25326b31B20e`](https://robinhoodchain.blockscout.com/address/0xD3454c90CD0e31460d02A972990b25326b31B20e), the address the app asks you to pay |

The app checks the network, token and treasury before your wallet signs anything. If a payment request ever names a
different address or token, do not send it.

To check all of this on the chain yourself:

```sh
node --experimental-strip-types chain.ts               # through Robinhood Chain's public RPC
node --experimental-strip-types chain.ts --rpc <url>   # through an RPC endpoint you trust
```

```
OK   network              chain id 4663 (Robinhood Chain)
OK   token                USDG, 6 decimals
OK   token not paused     transfers are open
OK   treasury not frozen  the treasury can send and receive USDG
```

It also prints the treasury's USDG and ETH balances, and exits with code 1 if anything does not match.

## Check the results yourself

You need [Node.js](https://nodejs.org) 22.6 or newer. Nothing to install.

```sh
git clone https://github.com/FreebieFinance/FreebieFinance
cd FreebieFinance
node --experimental-strip-types verify.ts              # the 20 newest results
node --experimental-strip-types verify.ts --limit 100  # more
node --experimental-strip-types verify.ts --asset ETH  # one asset only
node --experimental-strip-types verify.ts --id <id>    # one trade, by its id in the results log
node --experimental-strip-types verify.ts --json       # the same checks as JSON, for scripts and monitoring
```

On Node 23.6 or newer you can drop `--experimental-strip-types`.

For every result the checker answers two questions:

| Question | How it is checked | Exact? |
| --- | --- | --- |
| Does the result follow from the prices? | Recomputes win or loss from the published entry price, exit price and threshold with [`src/math.ts`](src/math.ts) | Yes. Any disagreement is a `FAIL` |
| Are the prices real? | Compares each price with Hyperliquid's public 1-minute trade candles for that minute and the minutes either side | Within 0.25%, with the actual gap printed |

```
OK   2026-12-13T20:39:42Z BTC up → published won, prices say won
     entry 48015.0 (market 47975–47994, 4.4 bps off); exit 48016.8 (market 47980–47994, 4.7 bps off)
```

<details>
<summary><b>Why the price check allows a small gap</b></summary>

<br>

Hyperliquid does not publish a history of its oracle price, so there is no public record of the exact figure the
server read. The closest public record is the trade candles. The oracle price normally sits a few basis points
(hundredths of a percent) from the trade price, so a price within 0.25% of the candles counts as consistent with the
market at that moment.

This shows a price was in line with the market. It cannot prove the exact figure to the cent, because nobody outside
Hyperliquid's nodes keeps that history. That is why every price is published.

</details>

Each trade gets one of three marks:

| Mark | Meaning |
| --- | --- |
| `OK` | The result follows from the prices, and both prices are in line with the market |
| `FAIL` | The result does not follow from the prices, or a price is out of line with the market |
| `N/A` | The result follows from the prices, but Hyperliquid returned no market data for that minute, so a price could not be compared |

The checker exits with code 1 if anything fails, and 2 if nothing failed but something could not be checked, so it can
run on a schedule. This repository does that: the [live check](.github/workflows/live.yml) runs both checkers against
the live results log and Robinhood Chain every day, and its badge at the top of this page shows the latest run.

### Run it with Docker

No Node.js needed. Each release is published as a container image with both checkers:

```sh
docker run --rm ghcr.io/freebiefinance/freebiefinance                         # the 20 newest results
docker run --rm ghcr.io/freebiefinance/freebiefinance verify.ts --limit 100   # any verify.ts options
docker run --rm ghcr.io/freebiefinance/freebiefinance chain.ts                # the Robinhood Chain check
```

## The results log

```
GET https://api.freebiefinance.com/api/freebie/results?limit=50
```

Public, no key. It lists every trade whose outcome is settled, newest first.

| Included | Never included |
| --- | --- |
| Asset, direction, rule version and threshold | Wallet address |
| Open, end and settle times | Merchant |
| Entry and exit prices, and when each was read | Purchase or payout amount |

`result` is `won`, `lost` or `void`. A void trade was not counted, usually because the purchase was reversed or
refunded, so it has no price outcome to check. Page back with `&before=<settledAt>&beforeId=<id>` from the last entry.

## Repository layout

```
programs/        the Solana program, in Rust
tests/           tests of the compiled program in a simulated Solana
scripts/         build the program, and check that its tests notice every missing safety check
fixtures/        cases both the program and the server are tested with, and real price accounts
docs/            how the program works
src/math.ts      win, loss and payout rules (same file as the server)
src/price.ts     price conversion to and from integer units
src/verify.ts    the checks
src/chain.ts     the on-chain checks of the network, USDG and the treasury
src/net.ts       HTTP with timeouts and retries
verify.ts        command-line results checker
chain.ts         command-line chain checker
Dockerfile       the checkers as a container image
test/            tests for the TypeScript rules and checks
```

Run the tests:

```sh
node --experimental-strip-types --test "test/*.test.ts"
```

## Reporting a problem

If a result does not check out, or you find a bug in these rules, tell us at
[freebiefinance.com/support](https://freebiefinance.com/support) with the trade id.
For security problems, see [SECURITY.md](SECURITY.md).

---

<p align="center">
  <img src=".github/assets/logo.jpg" alt="" width="56"><br>
  <sub>Freebie Finance · <a href="LICENSE">MIT License</a></sub>
</p>
