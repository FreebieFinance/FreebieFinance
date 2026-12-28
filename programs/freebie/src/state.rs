use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub admin: Pubkey,
    pub pending_admin: Pubkey,
    /// The card service's key. It can finish orders and run trades, and can send money nowhere else.
    pub operator: Pubkey,
    /// The one USDC account delivered orders are ever paid to.
    pub settlement: Pubkey,
    pub pending_settlement: Pubkey,
    pub settlement_change_at: i64,
    pub usdc_mint: Pubkey,
    pub max_order: u64,
    /// The most one trade can pay.
    pub max_payout: u64,
    /// The most that trades opened in one UTC day can pay together. Lost trades still count.
    pub max_per_day: u64,
    pub day: i64,
    pub day_used: u64,
    /// Prize money set aside for trades that are not finished.
    pub set_aside: u64,
    /// Applies to new trades only. Each trade keeps the rule it opened under.
    pub rule: Rule,
    pub orders_paused: bool,
    pub trades_paused: bool,
    pub bump: u8,
    pub reserved: [u8; 128],
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, PartialEq, Debug)]
pub struct Rule {
    pub version: u32,
    pub window: i64,
    pub threshold_bps: u16,
    /// Seconds a price may be late when it is not the very first one. See `price::at`.
    pub max_price_lag: i64,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, PartialEq, Debug)]
pub enum OrderStatus {
    Paid,
    Delivered,
    Refunded,
}

/// A card order. Never closed, so an order number can't be used twice.
#[account]
#[derive(InitSpace)]
pub struct Order {
    pub payer: Pubkey,
    pub id: [u8; 16],
    pub amount: u64,
    pub paid_at: i64,
    pub status: OrderStatus,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, PartialEq, Debug)]
pub enum Asset {
    Btc,
    Eth,
    Sol,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, PartialEq, Debug)]
pub enum TradeStatus {
    Open,
    Won,
    Lost,
    Paid,
    Void,
}

/// A Freebie Mode trade. Never closed, so its result stays public and can't be replayed.
#[account]
#[derive(InitSpace)]
pub struct Trade {
    pub id: [u8; 16],
    /// SHA-256 of the trade id, the wallet and a random salt. The wallet itself is only shown when
    /// a win is paid, so nobody can read someone's losses here.
    pub owner_hash: [u8; 32],
    pub asset: Asset,
    pub up: bool,
    pub max_payout: u64,
    pub rule: Rule,
    pub starts_at: i64,
    pub ends_at: i64,
    /// Prices are in units of 10^-8 dollars. Zero until recorded.
    pub entry_price: u64,
    pub entry_time: i64,
    pub exit_price: u64,
    pub exit_time: i64,
    pub status: TradeStatus,
    pub paid: u64,
    pub void_reason: u8,
    pub bump: u8,
}

#[event]
pub struct OrderPaid {
    pub payer: Pubkey,
    pub id: [u8; 16],
    pub amount: u64,
}

#[event]
pub struct OrderDelivered {
    pub payer: Pubkey,
    pub id: [u8; 16],
    pub amount: u64,
}

#[event]
pub struct OrderRefunded {
    pub payer: Pubkey,
    pub id: [u8; 16],
    pub amount: u64,
    pub by_payer: bool,
}

#[event]
pub struct TradeOpened {
    pub id: [u8; 16],
    pub asset: Asset,
    pub up: bool,
    pub max_payout: u64,
    pub starts_at: i64,
    pub ends_at: i64,
}

#[event]
pub struct TradeSettled {
    pub id: [u8; 16],
    pub entry_price: u64,
    pub exit_price: u64,
    pub won: bool,
}

#[event]
pub struct WinPaid {
    pub id: [u8; 16],
    pub wallet: Pubkey,
    pub amount: u64,
}

#[event]
pub struct TradeVoided {
    pub id: [u8; 16],
    pub had_won: bool,
    pub reason: u8,
}

#[event]
pub struct SettlementChangeProposed {
    pub settlement: Pubkey,
    pub change_at: i64,
}

#[event]
pub struct ConfigChanged {}
