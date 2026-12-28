//! Random actions in random order, compared after every step with a separate, simple set of books.

use std::collections::HashMap;

use freebie_tests::*;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

/// Small and repeatable: the same seed always gives the same run.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

struct Trade {
    user: usize,
    max: u64,
    up: bool,
    starts: i64,
    entry: Option<u64>,
    /// 0 open, 1 won, 2 lost, 3 paid, 4 void
    status: u8,
}

/// Returns how many wins were paid.
fn run(seed: u64) -> usize {
    let mut rng = Rng(seed * 7_919 + 1);
    let mut w = World::new();
    w.admin(
        "set_limits",
        &[&(175 * USD).to_le_bytes(), &(50 * USD).to_le_bytes(), &(5_000 * USD).to_le_bytes()],
    )
    .unwrap();
    let (admin, operator) = (w.admin.insecure_clone(), w.operator.insecure_clone());
    let users: Vec<_> = (0..3).map(|_| w.user(2_000 * USD)).collect();
    let house = w.user(0);

    let mut wallets = [2_000 * USD; 3];
    let (mut orders_held, mut settled, mut prizes, mut withdrawn) = (0, 0, 1_000 * USD, 0);
    let mut orders: Vec<(usize, Pubkey, u64, i64, bool)> = vec![];
    let mut trades: HashMap<[u8; 16], Trade> = HashMap::new();
    let mut ids: Vec<[u8; 16]> = vec![];

    for step in 0..500u64 {
        let u = rng.below(3) as usize;
        let mut id = [0; 16];
        id[..8].copy_from_slice(&step.to_le_bytes());
        match rng.below(10) {
            0 | 1 => {
                let amount = rng.below(200 * USD);
                let ok = w.pay_order(&users[u], id, amount).is_ok();
                assert_eq!(ok, (1..=175 * USD).contains(&amount) && amount <= wallets[u]);
                if ok {
                    wallets[u] -= amount;
                    orders_held += amount;
                    orders.push((u, w.order(&users[u].key.pubkey(), id), amount, w.now(), true));
                }
            }
            n @ 2..=4 if !orders.is_empty() => {
                let i = rng.below(orders.len() as u64) as usize;
                let (owner, key, amount, at, open) = orders[i];
                let (usdc, signer) = (users[owner].usdc, &users[owner].key);
                let (ok, allowed) = match n {
                    2 => (w.deliver(key, w.settlement, &operator).is_ok(), open),
                    3 => (w.give_back("refund_order", key, usdc, &operator).is_ok(), open),
                    _ => (
                        w.give_back("reclaim_order", key, usdc, signer).is_ok(),
                        open && w.now() >= at + 72 * 3_600,
                    ),
                };
                assert_eq!(ok, allowed);
                if ok {
                    orders[i].4 = false;
                    orders_held -= amount;
                    *(if n == 2 { &mut settled } else { &mut wallets[owner] }) += amount;
                }
            }
            5 => {
                let (max, up) = (rng.below(50 * USD) + 1, rng.below(2) == 0);
                let aside: u64 = trades.values().filter(|t| t.status < 2).map(|t| t.max).sum();
                let hash = owner_hash(id, &users[u].key.pubkey(), [5; 32]);
                let ok = w.open(id, hash, 2, up, max).is_ok();
                assert_eq!(
                    ok,
                    aside + max <= prizes,
                    "a trade opens exactly when its prize is there"
                );
                if ok {
                    let starts = w.now() + 5;
                    trades.insert(id, Trade { user: u, max, up, starts, entry: None, status: 0 });
                    ids.push(id);
                }
            }
            n @ 6..=8 if !ids.is_empty() => {
                let recent = ids.len().min(6);
                let id = ids[ids.len() - 1 - rng.below(recent as u64) as usize];
                let t = trades.get_mut(&id).unwrap();
                let cents = 5_900 + rng.below(160);
                let price = |time| Price::first(2, cents as f64 / 100.0, time);
                match (n, t.entry) {
                    (6, None) => {
                        let ok = w.read_price("record_entry", id, &price(t.starts)).is_ok();
                        assert_eq!(ok, t.status == 0);
                        t.entry = ok.then_some(cents);
                    }
                    (6, Some(entry)) => {
                        let ok =
                            w.read_price("settle_trade", id, &price(t.starts + WINDOW)).is_ok();
                        assert_eq!(ok, t.status == 0);
                        if ok {
                            let moved = cents as i64 - entry as i64;
                            let moved = if t.up { moved } else { -moved };
                            t.status = if moved > 0 && moved * 200 >= entry as i64 { 1 } else { 2 };
                        }
                    }
                    (7, _) => {
                        let amount = rng.below(t.max + t.max / 4) + 1;
                        let ok = w.pay_win(id, users[t.user].usdc, [5; 32], amount).is_ok();
                        assert_eq!(ok, t.status == 1 && amount <= t.max);
                        if ok {
                            t.status = 3;
                            prizes -= amount;
                            wallets[t.user] += amount;
                        }
                    }
                    _ if rng.below(4) == 0 => {
                        assert_eq!(w.void(id).is_ok(), t.status < 2);
                        t.status = if t.status < 2 { 4 } else { t.status };
                    }
                    _ => {}
                }
            }
            _ => {
                if rng.below(4) == 0 {
                    let aside: u64 = trades.values().filter(|t| t.status < 2).map(|t| t.max).sum();
                    let amount = rng.below(prizes / 4 + 1);
                    let ok = w.withdraw_prizes(&admin, house.usdc, amount).is_ok();
                    assert_eq!(ok, amount + aside <= prizes);
                    if ok {
                        prizes -= amount;
                        withdrawn += amount;
                    }
                }
                w.warp_to(w.now() + rng.below(40 * 3_600) as i64);
            }
        }

        // The two rules, in numbers.
        let aside: u64 = trades.values().filter(|t| t.status < 2).map(|t| t.max).sum();
        assert_eq!(w.balance(w.orders), orders_held, "order money is exactly the open orders");
        assert_eq!(w.balance(w.prizes), prizes);
        assert_eq!(w.set_aside(), aside);
        assert!(aside <= prizes, "every possible win is covered");
        for (u, wallet) in users.iter().zip(wallets) {
            assert_eq!(w.balance(u.usdc), wallet);
        }
        assert_eq!((w.balance(w.settlement), w.balance(house.usdc)), (settled, withdrawn));
    }
    trades.values().filter(|t| t.status == 3).count()
}

macro_rules! seeds {
    ($($name:ident $from:literal)*) => { $(#[test] fn $name() {
        assert!(($from..$from + 8).map(run).sum::<usize>() > 0, "no run ever paid a win");
    })* };
}
seeds! { runs_0 0  runs_8 8  runs_16 16  runs_24 24  runs_32 32  runs_40 40  runs_48 48  runs_56 56 }
