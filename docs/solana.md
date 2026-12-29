# The Move To Solana

Until 29 December 2026 a payment went to a company wallet and a server decided everything that followed. That worked, but
you had to trust it. On Solana, a program holds the money and applies the rules, and anyone can read both.

| | Before, on Robinhood Chain | Now, on Solana |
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
- [x] Server: Solana wallets and sign-in
- [x] Server: orders and refunds on the program
- [x] Server: Freebie Mode on the program
- [x] App: Solana wallets, payments and taking a payment back
- [x] Checker that reads the program and its trades from Solana: [`solana.ts`](../solana.ts)
- [x] Our own security review: the program, the server and the app. Not an outside audit
- [x] Mainnet, with small limits: 29 December 2026
- [ ] Card orders open
- [ ] Freebie Mode open

## On mainnet

| Limit at launch | |
|---|---|
| Largest order | $175 |
| Largest prize | $10 |
| Prizes per day, all trades together | $100 |
| Trade | 1 hour, wins from a 0.5% move your way |
| A price can be late by | 20 seconds at most |

The program is [`4NJbmSPWAypwK2ESCYsEf1tZshSpWpvtYcZSpXifsum4`](https://solscan.io/account/4NJbmSPWAypwK2ESCYsEf1tZshSpWpvtYcZSpXifsum4).
The right to upgrade it sits in its own wallet, apart from the admin wallet:
[`7vbcDtUMNY8gs11wyNHsDfn1LzGzsTgrFJgqvL85xguY`](https://solscan.io/account/7vbcDtUMNY8gs11wyNHsDfn1LzGzsTgrFJgqvL85xguY).
There has been no outside audit.
