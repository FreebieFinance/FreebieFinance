# Architecture

The program holds money in two USDC accounts that never mix:

| Account | Whose money | Leaves only |
|---|---|---|
| **Orders** | People who paid for a card order that is not finished | to settlement when delivered, or back to the payer |
| **Prizes** | Freebie Finance | to a winner, or back to us if no trade is waiting for it |

A prize can't be paid with money that belongs to someone's order.

## Orders

<img src="../assets/order.svg" alt="You pay into the program. The order is delivered or refunded. After 72 hours you can take the money back yourself." width="100%">

| Instruction | Who signs | What it does |
|---|---|---|
| `pay_order` | You | Moves the exact amount in and writes down who paid |
| `deliver_order` | Operator | The card has the money. The payment goes to the settlement account and nowhere else |
| `refund_order` | Operator | The card could not be loaded. The full amount goes back to the payer and nowhere else |
| `reclaim_order` | You | After 72 hours, if nobody finished the order. It can't be paused |

An order is finished once. Its account is never closed, so its number can't be used again. The payer is part of its
address, so nobody can use up a number that belongs to someone else.

What our server does with an order (built and tested, not released):

- It reads the order's own account, and only once the payment can no longer be undone. There is no list of transfers to
  match, so a payment can't be mixed up with someone else's.
- No card is ordered unless the program still holds the payment, and never for one older than 48 hours.
- A late payment or a wrong amount goes back in full. Under $0.10 we don't send it back, but the payer can reclaim it.
- If an answer from the network is lost, it simply tries again: the program refuses a second delivery or refund.

## Trades

<img src="../assets/trade.svg" alt="A trade opens before its price exists, runs for an hour, and a win is paid once the purchase clears." width="100%">

| Instruction | Who signs | What it does |
|---|---|---|
| `open_trade` | Operator | Sets the most it can pay aside, inside a limit per trade and per day |
| `record_entry` | Anyone | Reads the price at the start |
| `settle_trade` | Anyone | Reads the price at the end and decides the trade |
| `pay_win` | Operator | Pays the wallet the trade was opened for |
| `void_trade` | Operator | Ends a trade without paying, for example when the purchase was returned. The reason is public |

Each trade keeps the rule it was opened under. A new rule only applies to new trades.

What our server does with a trade (built and tested, not released):

- It opens one per eligible purchase, and only if the rule on chain is the one you accepted and the prize money is free.
- It brings the two prices as they are published. Anyone else can bring them too, under the same rules.
- If no price arrives in time, the trade is void. We don't pick another price.
- The program decides who won. Our database copies the result from the chain, never the other way round.
- A win is paid once the purchase clears. The checks run again right before the payment.

A void trade shows a reason:

| Code | Why |
|---|---|
| 1 | The purchase was returned or cancelled |
| 2 | The purchase never cleared |
| 3 | No price arrived in time |
| 4 | The rule changed before the trade opened |
| 9 | Something else |

## Privacy

Everything on Solana is public forever, so a trade does not name its owner. It holds a hash of the trade number, the
wallet and a random value. The wallet shows up only when a win is paid to it. Shops, categories and cards are never
written on chain.

## Admin

The admin can pause new orders and trades, change limits, the rule and the operator, and take out prize money that no
trade is waiting for. A new settlement account takes effect after 96 hours, in public. That is longer than the 72 hours
after which a payer can take their money back, so whoever paid before the change was announced can leave before it
applies. The admin can't stop a refund or a reclaim.
