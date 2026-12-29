# Changelog

## 2.0.0 (2026-12-29)

Freebie Finance moved to **Solana**. Payments are in **USDC** and a program holds them, not a company wallet. Pyth's signed
prices decide Freebie Mode, not our server. Card orders and Freebie Mode are not open to everyone yet.

- The program is on mainnet: `4NJbmSPWAypwK2ESCYsEf1tZshSpWpvtYcZSpXifsum4`, with small limits.
- `chain.ts`, the Robinhood Chain checker, is gone. `solana.ts` takes its place in the daily check and the container.
- `verify.ts` still compares every price with Hyperliquid's candles, now as a second source we don't use ourselves.
- The Solana program: card orders the payer can take back alone after 72 hours, and Freebie Mode trades whose prize is
  set aside before they start and whose result comes from Pyth's signed prices.
- Tests of the compiled program: every rule, random actions, and a script that removes each safety check.
- The program is 9% smaller: Anchor's on-chain interface instructions, which nothing here uses, are left out.
- `fixtures/results.json`: one list of cases that both the program and the server's `src/math.ts` are tested with.
- `solana.ts`: reads the program and any trade straight from Solana and checks that the prices give the result it shows.
  No library. Tested with accounts written by the compiled program.
- The app checks every prepared transaction itself before the wallet opens: see the security model.
- Our own security review of the program, the server and the app. In the program: a new settlement
  account now waits 96 hours, longer than the 72 after which a payer can leave; prices can be at most 30 seconds late
  instead of 60; and it can only be set up with real USDC. The docs now say how much room a late price leaves.
- Documentation of the architecture, the results, the security model and the move.

## 1.3.0 (2026-12-22)

The checkers now run every day on their own, and can be run from a container image without installing Node.js.

- A daily live check on GitHub runs both checkers against the live results log and Robinhood Chain, with a badge in
  the README.
- A Dockerfile for the checker. Every push builds it and runs the chain check inside it; version tags publish it to
  `ghcr.io/freebiefinance/freebiefinance`. README: how to run it.

## 1.2.0 (2026-12-17)

Freebie Finance moved from Elysium to **Robinhood Chain**. Card payments and Freebie Mode payouts are now in **USDG**
(Global Dollar, issued by Paxos), with network fees in ETH. Nothing about how a Freebie Mode result is decided changed:
the rules in `src/math.ts` and the Hyperliquid price source are the same.

- `chain.ts`: checks on Robinhood Chain itself that the network, the USDG contract and the treasury are the ones the
  app pays to, that USDG transfers are not paused and that the treasury is not frozen. `--rpc` to use your own
  endpoint, `--json` for scripts.
- README: where payments happen, with the chain id, the USDG contract and the treasury address.

## 1.1.0 (2026-12-15)

- `--json`: the same checks as JSON, for scripts and monitoring. Exits 1 on a failure, 2 if a price had no market data.
- `--asset ETH`: check one asset only.
- A price with no market data for its minute counts as not checked (N/A), never as a pass.
- Network calls time out and retry.
- Tests run on GitHub for every push and pull request (Node 22 and 24).
- Security policy: see [SECURITY.md](SECURITY.md).

## 1.0.0 (2026-12-13)

- The Freebie Mode rules (`src/math.ts`, the same file the server settles trades with) and a checker for the public
  results log.
