//! Which Pyth price decides a trade.
//!
//! Every Pyth price carries its own time and the time of the price before it. The price that decides
//! a moment is the first one at or after it, or, if the rule allows it, one a few seconds later.

use anchor_lang::{error::ErrorCode, prelude::*, Discriminator};

use crate::{error::FreebieError, math, state::Asset};

/// Pyth's receiver program on Solana. It checks Pyth's signatures and owns every price account.
pub const PYTH: Pubkey = pubkey!("rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp");

/// Pyth's price account, field for field. Read here directly, because the official library brings
/// in a lot of code that never runs on Solana.
#[derive(AnchorDeserialize, Clone)]
pub struct PriceUpdateV2 {
    pub write_authority: Pubkey,
    pub verification: Verification,
    pub feed_id: [u8; 32],
    pub price: i64,
    pub conf: u64,
    pub exponent: i32,
    pub publish_time: i64,
    pub prev_publish_time: i64,
    pub ema_price: i64,
    pub ema_conf: u64,
    pub posted_slot: u64,
}

#[derive(AnchorDeserialize, Clone, PartialEq)]
pub enum Verification {
    Partial { _signatures: u8 },
    Full,
}

impl Discriminator for PriceUpdateV2 {
    const DISCRIMINATOR: &'static [u8] = &[34, 241, 35, 99, 157, 126, 244, 205];
}

impl AccountDeserialize for PriceUpdateV2 {
    fn try_deserialize(buf: &mut &[u8]) -> Result<Self> {
        require!(buf.starts_with(Self::DISCRIMINATOR), ErrorCode::AccountDiscriminatorMismatch);
        Self::try_deserialize_unchecked(buf)
    }

    fn try_deserialize_unchecked(buf: &mut &[u8]) -> Result<Self> {
        let mut data = buf.get(8..).ok_or(ErrorCode::AccountDidNotDeserialize)?;
        Self::deserialize(&mut data).map_err(|_| ErrorCode::AccountDidNotDeserialize.into())
    }
}

impl AccountSerialize for PriceUpdateV2 {}

impl Owner for PriceUpdateV2 {
    fn owner() -> Pubkey {
        PYTH
    }
}

impl Asset {
    /// The Pyth feed this asset is read from. The IDs are listed at https://docs.pyth.network.
    pub fn feed(self) -> [u8; 32] {
        match self {
            Asset::Btc => hex("e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43"),
            Asset::Eth => hex("ff61491a931112ddf1bd8147cd1b641375f79f5825126d665480874634fd0ace"),
            Asset::Sol => hex("ef0d8b6fda2ceba41da15d4095d1da392a0d2f8ed0c6c7bc0f4cfac8c280b56d"),
        }
    }
}

/// The price for `moment`, in units of 10^-8 dollars, and the time it was published.
///
/// Accepted: the very first price at or after `moment`. Also accepted: one published at most
/// `max_lag` seconds after it, for prices read from Pyth's on-chain feeds, which skip some seconds.
/// With `max_lag` at zero only the first price counts. Above zero, whoever brings the price first
/// picks among those few seconds, so the rule keeps it small.
pub fn at(p: &PriceUpdateV2, asset: Asset, moment: i64, max_lag: i64) -> Result<(u64, i64)> {
    require!(
        p.verification == Verification::Full && p.feed_id == asset.feed(),
        FreebieError::WrongPrice
    );
    let late = p.publish_time.checked_sub(moment).ok_or(FreebieError::Overflow)?;
    let first = p.prev_publish_time < moment;
    // Two prices can share a second, so being on time is not enough on its own.
    let close = max_lag > 0 && late <= max_lag;
    require!(late >= 0 && (first || close), FreebieError::WrongPrice);
    let price = math::to_e8(p.price, p.exponent).ok_or(FreebieError::WrongPrice)?;
    Ok((price, p.publish_time))
}

fn hex(s: &str) -> [u8; 32] {
    let digit = |c: u8| if c <= b'9' { c - b'0' } else { c - b'a' + 10 };
    let mut out = [0; 32];
    for (byte, pair) in out.iter_mut().zip(s.as_bytes().chunks_exact(2)) {
        *byte = digit(pair[0]) << 4 | digit(pair[1]);
    }
    out
}
