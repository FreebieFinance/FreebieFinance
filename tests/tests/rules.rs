//! Every rule, one test each.

use freebie_tests::*;
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

const HOUR: i64 = 3_600;
const ID: [u8; 16] = [1; 16];
const SALT: [u8; 32] = [9; 32];

fn err(o: Outcome) -> String {
    o.expect_err("should have been refused")
}

/// A world with one paid $100 order.
fn paid() -> (World, User, Pubkey) {
    let mut w = World::new();
    let u = w.user(500 * USD);
    w.pay_order(&u, ID, 100 * USD).unwrap();
    let order = w.order(&u.key.pubkey(), ID);
    (w, u, order)
}

/// A world with one open $10 trade on BTC going up, and its owner.
fn opened() -> (World, User) {
    let mut w = World::new();
    let u = w.user(0);
    w.open(ID, owner_hash(ID, &u.key.pubkey(), SALT), 0, true, 10 * USD).unwrap();
    (w, u)
}

fn won() -> (World, User) {
    let (mut w, u) = opened();
    w.read_price("record_entry", ID, &Price::first(0, 48_000.0, START + 5)).unwrap();
    w.warp_to(START + 5 + WINDOW);
    w.read_price("settle_trade", ID, &Price::first(0, 48_240.0, START + 5 + WINDOW)).unwrap();
    assert_eq!(w.trade_status(ID), 1);
    (w, u)
}

// Setup

#[test]
fn only_the_upgrade_key_can_set_up() {
    let mut w = World::bare();
    let thief = Keypair::new();
    w.svm.airdrop(&thief.pubkey(), 1_000_000_000_000).unwrap();
    let ix = w.initialize_ix(&thief.pubkey());
    assert_eq!(err(w.send(ix, &[&thief])), "NotAllowed");
}

#[test]
fn it_can_only_be_set_up_with_real_usdc() {
    let mut w = World::bare();
    let (admin, mint) = (w.admin.insecure_clone(), w.svm.get_account(&w.usdc).unwrap());
    w.usdc = Pubkey::new_unique(); // a token that looks just like it
    w.svm.set_account(w.usdc, mint).unwrap();
    w.set_token(w.settlement, w.usdc, admin.pubkey(), 0);
    assert_eq!(err(w.send(w.initialize_ix(&admin.pubkey()), &[&admin])), "ConstraintAddress");
}

// Orders

#[test]
fn a_paid_order_waits_in_the_program_then_goes_to_settlement() {
    let (mut w, u, order) = paid();
    assert_eq!((w.balance(u.usdc), w.balance(w.orders)), (400 * USD, 100 * USD));
    let operator = w.operator.insecure_clone();
    w.deliver(order, w.settlement, &operator).unwrap();
    assert_eq!((w.balance(w.orders), w.balance(w.settlement)), (0, 100 * USD));
}

#[test]
fn an_order_is_finished_once() {
    let (mut w, u, order) = paid();
    let other = w.user(500 * USD); // someone else's money must stay out of reach
    w.pay_order(&other, ID, 175 * USD).unwrap();
    let operator = w.operator.insecure_clone();
    w.give_back("refund_order", order, u.usdc, &operator).unwrap();
    assert_eq!(w.balance(u.usdc), 500 * USD);
    assert_eq!(err(w.give_back("refund_order", order, u.usdc, &operator)), "OrderClosed");
    assert_eq!(err(w.deliver(order, w.settlement, &operator)), "OrderClosed");
    w.warp_to(START + 100 * HOUR);
    assert_eq!(err(w.give_back("reclaim_order", order, u.usdc, &u.key)), "OrderClosed");
    assert_eq!(w.balance(w.orders), 175 * USD);
}

#[test]
fn an_order_number_works_once_and_only_for_its_payer() {
    let (mut w, u, order) = paid();
    let operator = w.operator.insecure_clone();
    w.give_back("refund_order", order, u.usdc, &operator).unwrap();
    assert!(w.pay_order(&u, ID, 100 * USD).is_err(), "paid twice under one number");
    // Someone copying the number gets their own order and can't block anyone else's.
    let copycat = w.user(USD);
    w.pay_order(&copycat, ID, 1).unwrap();
}

#[test]
fn delivered_money_only_goes_to_settlement() {
    let (mut w, u, order) = paid();
    let operator = w.operator.insecure_clone();
    let mine = Pubkey::new_unique();
    w.set_token(mine, w.usdc, operator.pubkey(), 0);
    assert_eq!(err(w.deliver(order, mine, &operator)), "NotAllowed");
    assert_eq!(err(w.deliver(order, w.settlement, &u.key)), "NotAllowed");
}

#[test]
fn a_refund_only_goes_to_the_payer() {
    let (mut w, u, order) = paid();
    let operator = w.operator.insecure_clone();
    let mine = Pubkey::new_unique();
    w.set_token(mine, w.usdc, operator.pubkey(), 0);
    assert_eq!(err(w.give_back("refund_order", order, mine, &operator)), "ConstraintTokenOwner");
    assert_eq!(err(w.give_back("refund_order", order, u.usdc, &u.key)), "NotAllowed");
}

#[test]
fn the_payer_can_leave_alone_after_72_hours_even_when_paused() {
    let (mut w, u, order) = paid();
    w.admin("set_paused", &[&[1], &[1]]).unwrap();
    w.warp_to(START + 72 * HOUR - 1);
    assert_eq!(err(w.give_back("reclaim_order", order, u.usdc, &u.key)), "TooEarly");
    w.warp_to(START + 72 * HOUR);
    let stranger = w.user(0);
    assert_eq!(err(w.give_back("reclaim_order", order, u.usdc, &stranger.key)), "NotAllowed");
    w.give_back("reclaim_order", order, u.usdc, &u.key).unwrap();
    assert_eq!(w.balance(u.usdc), 500 * USD);
}

#[test]
fn order_limits_and_pause() {
    let mut w = World::new();
    let u = w.user(500 * USD);
    assert_eq!(err(w.pay_order(&u, ID, 0)), "Amount");
    assert_eq!(err(w.pay_order(&u, ID, 175 * USD + 1)), "Amount");
    w.admin("set_paused", &[&[1], &[0]]).unwrap();
    assert_eq!(err(w.pay_order(&u, ID, USD)), "Paused");
}

#[test]
fn only_usdc_pays_an_order() {
    let mut w = World::new();
    let mut u = w.user(0);
    let fake = Pubkey::new_unique();
    u.usdc = Pubkey::new_unique();
    w.set_token(u.usdc, fake, u.key.pubkey(), 500 * USD);
    assert_eq!(err(w.pay_order(&u, ID, USD)), "ConstraintTokenMint");
}

// Trades

#[test]
fn a_win_is_set_aside_at_the_start_and_paid_to_its_owner() {
    let (mut w, u) = won();
    assert_eq!(w.set_aside(), 10 * USD);
    w.pay_win(ID, u.usdc, SALT, 10 * USD).unwrap();
    assert_eq!((w.balance(u.usdc), w.set_aside(), w.trade_status(ID)), (10 * USD, 0, 3));
    assert_eq!(w.trade_prices(ID), (4_800_000_000_000, 4_824_000_000_000));
    assert_eq!(err(w.pay_win(ID, u.usdc, SALT, 10 * USD)), "TradeState");
}

#[test]
fn a_loss_frees_the_money_and_pays_nothing() {
    let (mut w, u) = opened();
    w.read_price("record_entry", ID, &Price::first(0, 48_000.0, START + 5)).unwrap();
    w.warp_to(START + 5 + WINDOW);
    w.read_price("settle_trade", ID, &Price::first(0, 48_239.99, START + 5 + WINDOW)).unwrap();
    assert_eq!((w.set_aside(), w.trade_status(ID)), (0, 2));
    assert_eq!(err(w.pay_win(ID, u.usdc, SALT, USD)), "TradeState");
    assert_eq!(err(w.void(ID)), "TradeState");
}

#[test]
fn only_the_first_price_after_each_moment_counts() {
    let (mut w, _) = opened();
    let start = START + 5;
    let good = Price::first(0, 48_000.0, start);
    let bad = |f: fn(&mut Price)| {
        let mut p = good.clone();
        f(&mut p);
        p
    };
    for (what, p) in [
        ("before the start", bad(|p| (p.time, p.prev) = (p.time - 1, p.prev - 1))),
        ("the second price", bad(|p| (p.time, p.prev) = (p.time + 1, p.prev + 1))),
        ("same second, not first", bad(|p| p.prev = p.time)),
        ("another asset", bad(|p| p.asset = 1)),
        ("not fully verified", bad(|p| p.full = false)),
        ("zero", bad(|p| p.price = 0)),
        ("negative", bad(|p| p.price = -1)),
    ] {
        assert_eq!(err(w.read_price("record_entry", ID, &p)), "WrongPrice", "{what}");
    }
    let forged = bad(|p| p.owner = Pubkey::new_unique());
    assert_eq!(err(w.read_price("record_entry", ID, &forged)), "AccountOwnedByWrongProgram");
    assert_eq!(err(w.read_price("settle_trade", ID, &good)), "TradeState"); // no entry yet

    // Pyth skipped some seconds: the first price is a little late, and still the only one.
    let late = Price { time: start + 9, prev: start - 1, ..good.clone() };
    w.read_price("record_entry", ID, &late).unwrap();
    assert_eq!(err(w.read_price("record_entry", ID, &late)), "TradeState");
    // The entry price can't settle the trade, and neither can anything before the end.
    assert_eq!(err(w.read_price("settle_trade", ID, &good)), "WrongPrice");
}

#[test]
fn the_entry_price_does_not_exist_when_the_trade_opens() {
    let (mut w, _) = opened();
    let now = Price::first(0, 48_000.0, START);
    assert_eq!(err(w.read_price("record_entry", ID, &now)), "WrongPrice");
}

#[test]
fn a_price_can_be_brought_days_later() {
    let (mut w, _) = opened();
    w.warp_to(START + 30 * 24 * HOUR);
    w.read_price("record_entry", ID, &Price::first(0, 48_000.0, START + 5)).unwrap();
    w.read_price("settle_trade", ID, &Price::first(0, 50_000.0, START + 5 + WINDOW)).unwrap();
    assert_eq!(w.trade_status(ID), 1);
}

#[test]
fn on_chain_prices_may_be_a_little_late_when_the_rule_says_so() {
    let mut w = World::new();
    w.admin("set_rule", &[&rule(WINDOW, 50, 30)]).unwrap();
    w.open(ID, [0; 32], 0, true, USD).unwrap();
    let start = START + 5;
    let p = |time| Price::first(0, 48_000.0, time);
    assert_eq!(err(w.read_price("record_entry", ID, &p(start - 1))), "WrongPrice");
    assert_eq!(err(w.read_price("record_entry", ID, &p(start + 31))), "WrongPrice");
    w.read_price("record_entry", ID, &p(start + 30)).unwrap();
}

#[test]
fn real_mainnet_price_accounts_are_read_right() {
    for asset in 0..3u8 {
        let mut w = World::new();
        let (key, data) = mainnet_prices(&mut w).swap_remove(usize::from(asset));
        let (price, time) = (u64_at(&data, 73), u64_at(&data, 93) as i64);
        w.warp_to(time - 5);
        w.open(ID, [0; 32], asset, true, USD).unwrap();
        w.read_price_account("record_entry", ID, key).unwrap();
        assert_eq!(w.trade_prices(ID).0, price);
    }
}

#[test]
fn a_win_goes_to_nobody_else_and_never_above_the_maximum() {
    let (mut w, u) = won();
    let thief = w.user(0);
    assert_eq!(err(w.pay_win(ID, thief.usdc, SALT, USD)), "WrongWallet");
    assert_eq!(err(w.pay_win(ID, u.usdc, [8; 32], USD)), "WrongWallet");
    assert_eq!(err(w.pay_win(ID, u.usdc, SALT, 10 * USD + 1)), "Amount");
    assert_eq!(err(w.pay_win(ID, u.usdc, SALT, 0)), "Amount");
    assert_eq!(err(w.pay_win_as(&u.key, ID, u.usdc, SALT, USD)), "NotAllowed");
    w.pay_win(ID, u.usdc, SALT, 4 * USD).unwrap(); // part of the purchase was returned
    assert_eq!((w.balance(u.usdc), w.set_aside()), (4 * USD, 0));
}

#[test]
fn trade_limits() {
    let mut w = World::new();
    let id = |n: u8| [n; 16];
    assert_eq!(err(w.open(id(1), [0; 32], 0, true, 50 * USD + 1)), "Amount");
    assert_eq!(err(w.open(id(1), [0; 32], 0, true, 0)), "Amount");
    for n in 1..=10 {
        w.open(id(n), [0; 32], 0, true, 50 * USD).unwrap();
    }
    assert_eq!(err(w.open(id(11), [0; 32], 0, true, 1)), "DailyLimit");
    w.void(id(1)).unwrap(); // ending a trade doesn't give the day's limit back
    assert_eq!(err(w.open(id(11), [0; 32], 0, true, 1)), "DailyLimit");
    w.warp_to(START + 24 * HOUR);
    w.open(id(11), [0; 32], 0, true, 50 * USD).unwrap();
    assert!(w.open(id(11), [0; 32], 0, true, USD).is_err(), "one number, two trades");
    w.admin("set_paused", &[&[0], &[1]]).unwrap();
    assert_eq!(err(w.open(id(12), [0; 32], 0, true, USD)), "Paused");
    let stranger = w.user(0);
    assert_eq!(err(w.open_as(&stranger.key, id(12), [0; 32], 0, true, USD)), "NotAllowed");
}

#[test]
fn a_trade_needs_free_prize_money() {
    let mut w = World::new();
    w.set_token(w.prizes, w.usdc, w.config, 60 * USD);
    w.open([1; 16], [0; 32], 0, true, 50 * USD).unwrap();
    assert_eq!(err(w.open([2; 16], [0; 32], 0, true, 10 * USD + 1)), "PrizeMoney");
    w.open([2; 16], [0; 32], 0, true, 10 * USD).unwrap();
}

#[test]
fn a_trade_can_be_voided_once_and_only_by_the_operator() {
    let (mut w, u) = won();
    assert_eq!(err(w.void_as(&u.key, ID)), "NotAllowed");
    w.void(ID).unwrap();
    assert_eq!((w.set_aside(), w.trade_status(ID)), (0, 4));
    assert_eq!(err(w.void(ID)), "TradeState");
    assert_eq!(err(w.pay_win(ID, u.usdc, SALT, USD)), "TradeState");
}

#[test]
fn a_new_rule_leaves_open_trades_alone() {
    let (mut w, _) = opened();
    w.admin("set_rule", &[&rule(60, 5_000, 0)]).unwrap();
    w.read_price("record_entry", ID, &Price::first(0, 48_000.0, START + 5)).unwrap();
    let after_new_window = Price::first(0, 48_240.0, START + 65);
    assert_eq!(err(w.read_price("settle_trade", ID, &after_new_window)), "WrongPrice");
    w.read_price("settle_trade", ID, &Price::first(0, 48_240.0, START + 5 + WINDOW)).unwrap();
    assert_eq!(w.trade_status(ID), 1);
}

// Admin

#[test]
fn set_aside_money_can_not_be_withdrawn() {
    let (mut w, _) = opened();
    let admin = w.admin.insecure_clone();
    let to = w.user(0);
    assert_eq!(err(w.withdraw_prizes(&admin, to.usdc, 990 * USD + 1)), "PrizeMoney");
    assert_eq!(err(w.withdraw_prizes(&to.key, to.usdc, USD)), "NotAllowed");
    w.withdraw_prizes(&admin, to.usdc, 990 * USD).unwrap();
    assert_eq!(w.balance(w.prizes), 10 * USD);
}

#[test]
fn a_new_settlement_account_takes_96_hours() {
    let (mut w, _, order) = paid();
    let (admin, operator) = (w.admin.insecure_clone(), w.operator.insecure_clone());
    let new = Pubkey::new_unique();
    w.set_token(new, w.usdc, admin.pubkey(), 0);
    assert_eq!(err(w.admin("apply_settlement", &[])), "TooEarly");
    assert_eq!(err(w.propose_settlement(&operator, new)), "NotAllowed");
    assert_eq!(err(w.propose_settlement(&admin, w.prizes)), "NotAllowed");
    w.propose_settlement(&admin, new).unwrap();
    w.warp_to(START + 96 * HOUR - 1);
    assert_eq!(err(w.admin("apply_settlement", &[])), "TooEarly");
    assert_eq!(err(w.deliver(order, new, &operator)), "NotAllowed");
    w.warp_to(START + 96 * HOUR);
    w.admin("apply_settlement", &[]).unwrap();
    w.deliver(order, new, &operator).unwrap();
    assert_eq!(w.balance(new), 100 * USD);
}

#[test]
fn a_stolen_admin_key_cannot_outrun_the_payer() {
    let (mut w, u, order) = paid();
    let (thief, admin) = (w.user(0), w.admin.insecure_clone());
    w.propose_settlement(&admin, thief.usdc).unwrap();
    w.admin("set_operator", &[thief.key.pubkey().as_ref()]).unwrap();
    w.warp_to(START + 72 * HOUR);
    assert_eq!(err(w.admin("apply_settlement", &[])), "TooEarly");
    assert_eq!(err(w.deliver(order, thief.usdc, &thief.key)), "NotAllowed");
    w.give_back("reclaim_order", order, u.usdc, &u.key).unwrap();
    assert_eq!(w.balance(u.usdc), 500 * USD);
}

#[test]
fn admin_changes_need_both_sides() {
    let mut w = World::new();
    let (old, new) = (w.admin.insecure_clone(), w.user(0).key);
    assert_eq!(err(w.admin_ix(&new, "accept_admin", &[])), "NotAllowed");
    w.admin("propose_admin", &[new.pubkey().as_ref()]).unwrap();
    assert_eq!(err(w.admin_ix(&new, "set_paused", &[&[1], &[1]])), "NotAllowed");
    w.admin_ix(&new, "accept_admin", &[]).unwrap();
    assert_eq!(err(w.admin_ix(&old, "set_paused", &[&[1], &[1]])), "NotAllowed");
    w.admin_ix(&new, "set_paused", &[&[1], &[1]]).unwrap();
}

#[test]
fn every_admin_action_refuses_everyone_else() {
    let mut w = World::new();
    let operator = w.operator.insecure_clone();
    let key = Pubkey::new_unique();
    let limits = [0; 24];
    let calls: [(&str, &[u8]); 6] = [
        ("set_paused", &[1, 1]),
        ("set_limits", &limits),
        ("set_operator", key.as_ref()),
        ("set_rule", &rule(60, 1, 0)),
        ("propose_admin", key.as_ref()),
        ("apply_settlement", &[]),
    ];
    for (name, args) in calls {
        assert_eq!(err(w.admin_ix(&operator, name, &[args])), "NotAllowed", "{name}");
    }
}

#[test]
fn a_rule_out_of_range_is_refused() {
    let mut w = World::new();
    for bad in [
        rule(59, 50, 0),
        rule(7 * 86_400 + 1, 50, 0),
        rule(60, 0, 0),
        rule(60, 10_001, 0),
        rule(60, 50, 31),
        rule(60, 50, -1),
    ] {
        assert_eq!(err(w.admin("set_rule", &[&bad])), "BadRule");
    }
}

#[test]
fn a_replaced_operator_key_stops_working() {
    let (mut w, _, order) = paid();
    let (old, new) = (w.operator.insecure_clone(), w.user(0).key);
    w.admin("set_operator", &[new.pubkey().as_ref()]).unwrap();
    assert_eq!(err(w.deliver(order, w.settlement, &old)), "NotAllowed");
    w.deliver(order, w.settlement, &new).unwrap();
}
