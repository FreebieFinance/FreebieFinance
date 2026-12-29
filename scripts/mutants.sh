#!/bin/bash
# Removes one safety check at a time and expects the tests to notice.
cd "$(dirname "$0")/.." || exit 1
root=$PWD
(cd tests && cargo test >/dev/null 2>&1) || { echo "The tests must pass before this means anything."; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/base"
cp -R Cargo.toml Cargo.lock programs "$work/base/"
(cd "$work/base" && "$root/scripts/build.sh" >/dev/null 2>&1) || exit 1 # warm copy, so each one builds fast
n=0
try() { # name, file, text to find, replacement
  n=$((n + 1))
  one "$n" "$@" >"$work/$(printf %02d "$n").log" &
  [ $((n % 4)) -eq 0 ] && wait
}
one() {
  dir="$work/$1"
  cp -R "$work/base" "$dir"
  python3 - "$dir/programs/freebie/src/$3" "$4" "$5" <<'P' || { echo "STALE   $2"; return; }
import sys
path, old, new = sys.argv[1:]
s = open(path).read()
sys.exit(1) if old not in s else open(path, "w").write(s.replace(old, new))
P
  (cd "$dir" && "$root/scripts/build.sh" >/dev/null 2>&1) || { echo "NOBUILD $2"; return; }
  if (cd tests && PROGRAM_SO="$dir/target/deploy/freebie.so" cargo test >/dev/null 2>&1); then
    echo "MISSED  $2"
  else
    echo "caught  $2"
  fi
  rm -rf "$dir"
}
try "an order is finished once"     lib.rs   'self.status == OrderStatus::Paid' 'self.status != OrderStatus::Paid || self.amount > 0'
try "72 hours before a reclaim"     lib.rs   'unix_timestamp >= free_at' 'unix_timestamp >= free_at - 1'
try "only the payer reclaims"       lib.rs   'require_keys_eq!(a.signer.key(), a.order.payer, FreebieError::NotAllowed);' ''
try "only the operator refunds"     lib.rs   'ctx.accounts.config.operator,
            FreebieError::NotAllowed' 'ctx.accounts.signer.key(),
            FreebieError::NotAllowed'
try "refunds go to the payer"       lib.rs   'token::mint = config.usdc_mint, token::authority = order.payer' 'token::mint = config.usdc_mint'
try "deliveries go to settlement"   lib.rs   'has_one = operator @ FreebieError::NotAllowed,
        has_one = settlement @ FreebieError::NotAllowed' 'has_one = operator @ FreebieError::NotAllowed'
try "the order limit"               lib.rs   'amount <= a.config.max_order' 'amount < u64::MAX'
try "the prize is there"            lib.rs   'config.set_aside <= ctx.accounts.prizes_usdc.amount' 'config.set_aside < u64::MAX'
try "the prize is set aside"        lib.rs   'config.set_aside = add(config.set_aside, max_payout)?;' ''
try "set aside stays put"           lib.rs   'require!(amount <= free, FreebieError::PrizeMoney);' 'let _ = free;'
try "the daily limit"               lib.rs   'config.day_used <= config.max_per_day' 'config.day_used < u64::MAX'
try "the most one trade can pay"    lib.rs   'max_payout <= config.max_payout' 'max_payout < u64::MAX'
try "only a win is paid"            lib.rs   'require!(a.trade.status == TradeStatus::Won, FreebieError::TradeState);' ''
try "a win pays at most its prize"  lib.rs   'amount <= a.trade.max_payout' 'amount < u64::MAX'
try "a win goes to its owner"       lib.rs   'hash == a.trade.owner_hash' 'hash != [0; 32]'
try "entry is written once"         lib.rs   't.entry_price == 0, ' 't.entry_price < u64::MAX, '
try "the trade starts later"        lib.rs   'START_DELAY: i64 = 5' 'START_DELAY: i64 = 0'
try "trades keep their rule"        lib.rs   't.ends_at, t.rule.max_price_lag' 't.starts_at + ctx.accounts.config.rule.window, t.rule.max_price_lag'
try "the settlement delay"          lib.rs   '>= config.settlement_change_at' '>= 0'
try "leaving before a new account"  lib.rs   'SETTLEMENT_DELAY: i64 = 96' 'SETTLEMENT_DELAY: i64 = 71'
try "only real USDC"                lib.rs   '#[account(address = USDC)]' ''
try "a cap on late prices"          lib.rs   'MOST_PRICE_LAG: i64 = 30' 'MOST_PRICE_LAG: i64 = 31'
try "only the upgrade key sets up"  lib.rs   'program_data.upgrade_authority_address == Some(admin.key())' 'program_data.slot < u64::MAX'
try "fully verified prices"         price.rs 'p.verification == Verification::Full && ' ''
try "the right asset"               price.rs ' && p.feed_id == asset.feed()' ''
try "never a price from before"     price.rs 'late >= 0 && ' ''
try "only the first price"          price.rs 'max_lag > 0 && late <= max_lag' 'late <= max_lag + 30'
try "one price per second"        price.rs 'max_lag > 0 && ' ''
wait
cat "$work"/*.log
! grep -qv "^caught" "$work"/*.log -h
