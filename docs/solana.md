# The Move To Solana

Today Freebie Finance takes a payment to a company wallet and a server decides everything that follows. That works, but
you have to trust it. On Solana, a program holds the money and applies the rules, and anyone can read both.

| | Robinhood Chain, today | Solana |
|---|---|---|
| Dollar | USDG | USDC |
| Who holds a payment | Our wallet | The program |
| If a card can't be loaded | Our server refunds you | The same, and after 72 hours you can take it back without us |
| Freebie Mode prices | Hyperliquid, read by our server | Pyth, checked by the program |
| Prize money | In the same wallet as payments | Its own account, set aside before each trade |

## Progress

- [x] Check that Pyth's prices on Solana can decide a trade
- [x] The program: orders, trades, limits, admin
- [x] Tests: every rule, random actions, and removing each safety check
- [x] Server: Solana wallets and sign-in (built and tested, not released)
- [x] Server: orders and refunds on the program (built and tested, not released)
- [x] Server: Freebie Mode on the program (built and tested, not released)
- [x] App: Solana wallets, payments and taking a payment back (built and tested, not released)
- [x] Checker that reads the program and its trades from Solana: [`solana.ts`](../solana.ts)
- [x] Our own security review: the program, the server and the app. Not an outside audit
- [ ] Mainnet, with small limits

> [!IMPORTANT]
> The program is **not on Solana mainnet yet**. Don't send money to it. When it is live, its address will be in the
> [main README](../README.md) and in the app.
