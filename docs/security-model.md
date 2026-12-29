# Security Model

## The two rules

> **1.** A paid order is delivered or refunded. If we do neither, the payer takes the money back alone.
>
> **2.** A win's money is set aside before the trade starts, and Pyth's signed prices decide it, not us.

## What the program enforces

- **An order is finished once.** It can't be both delivered and refunded, and its number can't be used again.
- **Order money has two destinations:** the settlement account or the payer.
- **The way out can't be blocked.** Pausing stops new orders, not refunds or reclaims.
- **Every open trade is covered.** A trade only opens if its prize is there and not promised to another trade.
- **Prices are signed and pinned to a moment.** Unsigned, partly verified, early, late and wrong-asset prices are refused.
- **A win only goes to the wallet the trade was opened for.**
- **Limits** per order, per trade and per day.
- **Changing where delivered money goes takes 96 hours**, in public. After 72 a payer can already leave.
- **It only takes real USDC.** Setting it up with any other token fails.

## What the app asks your wallet to sign

Signing in is a text message, not a transaction. It can't move money, works once and expires after 5 minutes:

```text
<the site you are on> wants you to sign in with your Solana account:
<your wallet>

Sign in to Freebie Finance. This signature does not move any funds.

Nonce: <64 letters and digits, new every time>
```

Seeing a card's number takes a second message that names that card and expires after 2 minutes. Neither signature can be
used for the other. **If the first line is not the site you are on, don't sign.**

Paying for an order is one transaction with one Freebie instruction, `pay_order`, for the exact amount you were shown. Your
wallet pays the network fee. We prepare it but never sign it, and paying the same order twice is impossible.

### The app doesn't trust our server either

Before your wallet opens, the page takes the prepared transaction apart and refuses it unless all of this is true:

| Checked | Has to be |
|---|---|
| Signer and fee payer | Your wallet, and nobody else |
| Program | The Freebie program, whose address is written into the page |
| Instructions | One Freebie instruction, plus at most the network's own fee settings, with a cap on the fee |
| Order and amount | Exactly the order and total on your screen |

So a server that was broken into can't have you sign a different amount, a different order or a plain transfer.

### Taking a payment back

If an order is still unfinished 72 hours after you paid, the app shows it with a **Take it back** button. It
makes your USDC account again if you closed it, then calls `reclaim_order`, and the app checks both steps first. The
whole payment goes back to the wallet that paid, also while new orders are paused. The rule is in the program, so any tool that can send `reclaim_order` works as well as our app.

## How it is tested

- Every rule has a test against the compiled program, including real Pyth price accounts from mainnet.
- Random actions in random order run against a separate, simple set of books. All balances are compared after every one.
- [`scripts/mutants.sh`](../scripts/mutants.sh) removes one safety check at a time, 28 in all. The tests have to notice
  each one.

## What it can't protect against

- **The program can't see a card.** It trusts our server that a card was loaded or a purchase was completed.
- **We can void a winning trade.** That it had won and the reason we gave are public, but the program can't judge the
  reason.
- **A stolen operator key** can't send order money anywhere but settlement or the payer. It could open made-up trades
  and win some of them, up to the daily limit.
- **A few seconds of choice.** Whoever brings a price first, us or anyone else, picks among the prices of the first
  seconds after the moment, at most as many as the rule allows. See [results](results.md#reading-from-the-chain).
- **A stolen admin key** can't take an order paid before the theft, if its payer leaves in time. It could redirect the
  money of later orders after 96 hours.
- **A reclaim after delivery.** If a card was loaded but the order was never marked delivered for 72 hours, the payer
  could take the money back too. That risk is ours, not yours.
- **Upgrades.** Whoever holds the upgrade key can change the program.
- **Others.** Prices depend on Pyth, and the issuer of USDC can freeze accounts.
- **The unknown.** There has been no outside audit.

Found a problem? See [SECURITY.md](../SECURITY.md).
