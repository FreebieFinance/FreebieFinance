//! The Freebie Finance program.
//!
//! Two rules:
//!
//! 1. A paid order is delivered or refunded. If we do neither, the payer takes the money back alone.
//! 2. A win's money is set aside before the trade starts, and Pyth's signed prices decide it, not us.
//!
//! Order money and prize money are in two separate accounts, so a prize is never paid with money
//! that belongs to someone's order.

use anchor_lang::{prelude::*, solana_program::bpf_loader_upgradeable};
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};
use solana_sha256_hasher::hashv;

pub mod error;
pub mod math;
pub mod price;
pub mod state;

use error::FreebieError;
use price::PriceUpdateV2;
use state::*;

declare_id!("4NJbmSPWAypwK2ESCYsEf1tZshSpWpvtYcZSpXifsum4");

/// After this long a payer can take back an order nobody finished.
pub const RECLAIM_AFTER: i64 = 72 * 60 * 60;
/// Longer than RECLAIM_AFTER on purpose: whoever paid before a change was proposed can leave first.
pub const SETTLEMENT_DELAY: i64 = 96 * 60 * 60;
/// Circle's USDC. Set up with any other token, the program could never take a real payment.
pub const USDC: Pubkey = pubkey!("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");
/// The latest a price may ever be, whatever the rule says.
pub const MOST_PRICE_LAG: i64 = 30;
/// A trade starts this long after it is opened, so its entry price does not exist yet.
pub const START_DELAY: i64 = 5;
const DAY: i64 = 24 * 60 * 60;

#[program]
pub mod freebie {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        operator: Pubkey,
        max_order: u64,
        max_payout: u64,
        max_per_day: u64,
        rule: NewRule,
    ) -> Result<()> {
        ctx.accounts.config.set_inner(Config {
            admin: ctx.accounts.admin.key(),
            pending_admin: Pubkey::default(),
            operator,
            settlement: ctx.accounts.settlement.key(),
            pending_settlement: Pubkey::default(),
            settlement_change_at: 0,
            usdc_mint: ctx.accounts.usdc_mint.key(),
            max_order,
            max_payout,
            max_per_day,
            day: 0,
            day_used: 0,
            set_aside: 0,
            rule: rule.checked(1)?,
            orders_paused: false,
            trades_paused: false,
            bump: ctx.bumps.config,
            reserved: [0; 128],
        });
        Ok(())
    }

    // Card orders.

    /// Pays for a card or a top-up. The money waits here until the order is finished.
    pub fn pay_order(ctx: Context<PayOrder>, id: [u8; 16], amount: u64) -> Result<()> {
        let a = ctx.accounts;
        require!(!a.config.orders_paused, FreebieError::Paused);
        require!(amount > 0 && amount <= a.config.max_order, FreebieError::Amount);
        token::transfer(
            CpiContext::new(
                a.token_program.to_account_info(),
                Transfer {
                    from: a.payer_usdc.to_account_info(),
                    to: a.orders_usdc.to_account_info(),
                    authority: a.payer.to_account_info(),
                },
            ),
            amount,
        )?;
        a.order.set_inner(Order {
            payer: a.payer.key(),
            id,
            amount,
            paid_at: Clock::get()?.unix_timestamp,
            status: OrderStatus::Paid,
            bump: ctx.bumps.order,
        });
        emit!(OrderPaid { payer: a.payer.key(), id, amount });
        Ok(())
    }

    /// The card has the money, so the payment moves on to the settlement account.
    pub fn deliver_order(ctx: Context<DeliverOrder>) -> Result<()> {
        let a = ctx.accounts;
        a.order.finish(OrderStatus::Delivered)?;
        a.config.pay(&a.token_program, &a.orders_usdc, &a.settlement, a.order.amount)?;
        emit!(OrderDelivered { payer: a.order.payer, id: a.order.id, amount: a.order.amount });
        Ok(())
    }

    /// The card could not be loaded, so the payer gets the full amount back. Never paused.
    pub fn refund_order(ctx: Context<ReturnOrder>) -> Result<()> {
        require_keys_eq!(
            ctx.accounts.signer.key(),
            ctx.accounts.config.operator,
            FreebieError::NotAllowed
        );
        ctx.accounts.give_back(false)
    }

    /// The payer's own way out: if nobody finished the order in time, they take the money back
    /// without us. Never paused.
    pub fn reclaim_order(ctx: Context<ReturnOrder>) -> Result<()> {
        let a = ctx.accounts;
        require_keys_eq!(a.signer.key(), a.order.payer, FreebieError::NotAllowed);
        let free_at = add_time(a.order.paid_at, RECLAIM_AFTER)?;
        require!(Clock::get()?.unix_timestamp >= free_at, FreebieError::TooEarly);
        a.give_back(true)
    }

    // Freebie Mode trades.

    /// Opens a trade and sets its prize money aside. There is no price here on purpose: the trade
    /// starts a few seconds from now, and the entry price is the first one after that.
    pub fn open_trade(
        ctx: Context<OpenTrade>,
        id: [u8; 16],
        owner_hash: [u8; 32],
        asset: Asset,
        up: bool,
        max_payout: u64,
    ) -> Result<()> {
        let config = &mut ctx.accounts.config;
        require!(!config.trades_paused, FreebieError::Paused);
        require!(max_payout > 0 && max_payout <= config.max_payout, FreebieError::Amount);
        let now = Clock::get()?.unix_timestamp;
        if config.day != now / DAY {
            config.day = now / DAY;
            config.day_used = 0;
        }
        config.day_used = add(config.day_used, max_payout)?;
        require!(config.day_used <= config.max_per_day, FreebieError::DailyLimit);
        config.set_aside = add(config.set_aside, max_payout)?;
        require!(config.set_aside <= ctx.accounts.prizes_usdc.amount, FreebieError::PrizeMoney);

        let starts_at = add_time(now, START_DELAY)?;
        let ends_at = add_time(starts_at, config.rule.window)?;
        ctx.accounts.trade.set_inner(Trade {
            id,
            owner_hash,
            asset,
            up,
            max_payout,
            rule: config.rule,
            starts_at,
            ends_at,
            entry_price: 0,
            entry_time: 0,
            exit_price: 0,
            exit_time: 0,
            status: TradeStatus::Open,
            paid: 0,
            void_reason: 0,
            bump: ctx.bumps.trade,
        });
        emit!(TradeOpened { id, asset, up, max_payout, starts_at, ends_at });
        Ok(())
    }

    /// Writes down the entry price. Anyone can do it, and it can be done late.
    pub fn record_entry(ctx: Context<ReadPrice>) -> Result<()> {
        let t = &mut ctx.accounts.trade;
        require!(t.status == TradeStatus::Open && t.entry_price == 0, FreebieError::TradeState);
        (t.entry_price, t.entry_time) =
            price::at(&ctx.accounts.price, t.asset, t.starts_at, t.rule.max_price_lag)?;
        Ok(())
    }

    /// Reads the exit price and decides the trade. Anyone can do it, and it can be done late.
    pub fn settle_trade(ctx: Context<ReadPrice>) -> Result<()> {
        let t = &mut ctx.accounts.trade;
        require!(t.status == TradeStatus::Open && t.entry_price > 0, FreebieError::TradeState);
        (t.exit_price, t.exit_time) =
            price::at(&ctx.accounts.price, t.asset, t.ends_at, t.rule.max_price_lag)?;
        let won = math::is_win(t.up, t.entry_price, t.exit_price, t.rule.threshold_bps);
        if won {
            t.status = TradeStatus::Won;
        } else {
            t.status = TradeStatus::Lost;
            ctx.accounts.config.release(t.max_payout)?;
        }
        emit!(TradeSettled { id: t.id, entry_price: t.entry_price, exit_price: t.exit_price, won });
        Ok(())
    }

    /// Pays a win to the wallet the trade was opened for. The amount can be lower than what was set
    /// aside when part of the purchase was returned.
    pub fn pay_win(ctx: Context<PayWin>, salt: [u8; 32], amount: u64) -> Result<()> {
        let a = ctx.accounts;
        require!(a.trade.status == TradeStatus::Won, FreebieError::TradeState);
        require!(amount > 0 && amount <= a.trade.max_payout, FreebieError::Amount);
        let wallet = a.wallet_usdc.owner;
        let hash = hashv(&[&a.trade.id, wallet.as_ref(), &salt]).to_bytes();
        require!(hash == a.trade.owner_hash, FreebieError::WrongWallet);
        a.trade.status = TradeStatus::Paid;
        a.trade.paid = amount;
        a.config.release(a.trade.max_payout)?;
        a.config.pay(&a.token_program, &a.prizes_usdc, &a.wallet_usdc, amount)?;
        emit!(WinPaid { id: a.trade.id, wallet, amount });
        Ok(())
    }

    /// Ends a trade without paying, for example when the purchase was returned. The reason is
    /// public, and so is whether the trade had won.
    pub fn void_trade(ctx: Context<VoidTrade>, reason: u8) -> Result<()> {
        let t = &mut ctx.accounts.trade;
        let had_won = t.status == TradeStatus::Won;
        require!(had_won || t.status == TradeStatus::Open, FreebieError::TradeState);
        t.status = TradeStatus::Void;
        t.void_reason = reason;
        ctx.accounts.config.release(t.max_payout)?;
        emit!(TradeVoided { id: t.id, had_won, reason });
        Ok(())
    }

    // Admin. None of these can touch an order's money or prize money that is set aside.

    /// Takes out prize money that no trade is waiting for.
    pub fn withdraw_prizes(ctx: Context<WithdrawPrizes>, amount: u64) -> Result<()> {
        let a = &ctx.accounts;
        let free = a.prizes_usdc.amount.saturating_sub(a.config.set_aside);
        require!(amount <= free, FreebieError::PrizeMoney);
        a.config.pay(&a.token_program, &a.prizes_usdc, &a.to, amount)
    }

    pub fn set_paused(ctx: Context<AdminOnly>, orders: bool, trades: bool) -> Result<()> {
        ctx.accounts.config.orders_paused = orders;
        ctx.accounts.config.trades_paused = trades;
        emit!(ConfigChanged {});
        Ok(())
    }

    pub fn set_limits(
        ctx: Context<AdminOnly>,
        max_order: u64,
        max_payout: u64,
        max_per_day: u64,
    ) -> Result<()> {
        let config = &mut ctx.accounts.config;
        config.max_order = max_order;
        config.max_payout = max_payout;
        config.max_per_day = max_per_day;
        emit!(ConfigChanged {});
        Ok(())
    }

    pub fn set_operator(ctx: Context<AdminOnly>, operator: Pubkey) -> Result<()> {
        ctx.accounts.config.operator = operator;
        emit!(ConfigChanged {});
        Ok(())
    }

    /// Only new trades follow a new rule.
    pub fn set_rule(ctx: Context<AdminOnly>, rule: NewRule) -> Result<()> {
        let config = &mut ctx.accounts.config;
        let version = config.rule.version.checked_add(1).ok_or(FreebieError::Overflow)?;
        config.rule = rule.checked(version)?;
        emit!(ConfigChanged {});
        Ok(())
    }

    /// Starts the waiting period for a new settlement account, so everyone can see it coming.
    pub fn propose_settlement(ctx: Context<ProposeSettlement>) -> Result<()> {
        let change_at = add_time(Clock::get()?.unix_timestamp, SETTLEMENT_DELAY)?;
        let config = &mut ctx.accounts.config;
        config.pending_settlement = ctx.accounts.settlement.key();
        config.settlement_change_at = change_at;
        emit!(SettlementChangeProposed { settlement: config.pending_settlement, change_at });
        Ok(())
    }

    pub fn apply_settlement(ctx: Context<AdminOnly>) -> Result<()> {
        let config = &mut ctx.accounts.config;
        require!(
            config.pending_settlement != Pubkey::default()
                && Clock::get()?.unix_timestamp >= config.settlement_change_at,
            FreebieError::TooEarly
        );
        config.settlement = config.pending_settlement;
        config.pending_settlement = Pubkey::default();
        emit!(ConfigChanged {});
        Ok(())
    }

    pub fn propose_admin(ctx: Context<AdminOnly>, admin: Pubkey) -> Result<()> {
        ctx.accounts.config.pending_admin = admin;
        Ok(())
    }

    pub fn accept_admin(ctx: Context<AcceptAdmin>) -> Result<()> {
        let config = &mut ctx.accounts.config;
        config.admin = config.pending_admin;
        config.pending_admin = Pubkey::default();
        emit!(ConfigChanged {});
        Ok(())
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy)]
pub struct NewRule {
    pub window: i64,
    pub threshold_bps: u16,
    pub max_price_lag: i64,
}

impl NewRule {
    fn checked(self, version: u32) -> Result<Rule> {
        let Self { window, threshold_bps, max_price_lag } = self;
        require!(
            (60..=7 * DAY).contains(&window)
                && (1..=10_000).contains(&threshold_bps)
                && (0..=MOST_PRICE_LAG).contains(&max_price_lag),
            FreebieError::BadRule
        );
        Ok(Rule { version, window, threshold_bps, max_price_lag })
    }
}

impl Order {
    /// An order is finished once, one way or the other.
    fn finish(&mut self, status: OrderStatus) -> Result<()> {
        require!(self.status == OrderStatus::Paid, FreebieError::OrderClosed);
        self.status = status;
        Ok(())
    }
}

impl Config {
    fn release(&mut self, amount: u64) -> Result<()> {
        self.set_aside = self.set_aside.checked_sub(amount).ok_or(FreebieError::Overflow)?;
        Ok(())
    }
}

trait Pay<'info> {
    fn pay(
        &self,
        program: &Program<'info, Token>,
        from: &Account<'info, TokenAccount>,
        to: &Account<'info, TokenAccount>,
        amount: u64,
    ) -> Result<()>;
}

impl<'info> Pay<'info> for Account<'info, Config> {
    fn pay(
        &self,
        program: &Program<'info, Token>,
        from: &Account<'info, TokenAccount>,
        to: &Account<'info, TokenAccount>,
        amount: u64,
    ) -> Result<()> {
        token::transfer(
            CpiContext::new_with_signer(
                program.to_account_info(),
                Transfer {
                    from: from.to_account_info(),
                    to: to.to_account_info(),
                    authority: self.to_account_info(),
                },
                &[&[b"config", &[self.bump]]],
            ),
            amount,
        )
    }
}

fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or_else(|| error!(FreebieError::Overflow))
}

fn add_time(a: i64, b: i64) -> Result<i64> {
    a.checked_add(b).ok_or_else(|| error!(FreebieError::Overflow))
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(init, payer = admin, space = 8 + Config::INIT_SPACE, seeds = [b"config"], bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(address = USDC)]
    pub usdc_mint: Box<Account<'info, Mint>>,
    #[account(
        init,
        payer = admin,
        seeds = [b"orders"],
        bump,
        token::mint = usdc_mint,
        token::authority = config
    )]
    pub orders_usdc: Box<Account<'info, TokenAccount>>,
    #[account(
        init,
        payer = admin,
        seeds = [b"prizes"],
        bump,
        token::mint = usdc_mint,
        token::authority = config
    )]
    pub prizes_usdc: Box<Account<'info, TokenAccount>>,
    #[account(
        token::mint = usdc_mint,
        constraint = settlement.owner != config.key() @ FreebieError::NotAllowed
    )]
    pub settlement: Box<Account<'info, TokenAccount>>,
    /// Only whoever may upgrade the program can set it up, so nobody can get in first.
    #[account(
        seeds = [crate::ID.as_ref()],
        bump,
        seeds::program = bpf_loader_upgradeable::ID,
        constraint = program_data.upgrade_authority_address == Some(admin.key())
            @ FreebieError::NotAllowed
    )]
    pub program_data: Box<Account<'info, ProgramData>>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(id: [u8; 16])]
pub struct PayOrder<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [b"config"], bump = config.bump)]
    pub config: Account<'info, Config>,
    /// The payer is part of the address, so nobody can use up someone else's order number.
    #[account(
        init,
        payer = payer,
        space = 8 + Order::INIT_SPACE,
        seeds = [b"order", payer.key().as_ref(), id.as_ref()],
        bump
    )]
    pub order: Account<'info, Order>,
    #[account(mut, token::mint = config.usdc_mint, token::authority = payer)]
    pub payer_usdc: Account<'info, TokenAccount>,
    #[account(mut, seeds = [b"orders"], bump)]
    pub orders_usdc: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct DeliverOrder<'info> {
    pub operator: Signer<'info>,
    #[account(
        seeds = [b"config"],
        bump = config.bump,
        has_one = operator @ FreebieError::NotAllowed,
        has_one = settlement @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(mut)]
    pub order: Account<'info, Order>,
    #[account(mut, seeds = [b"orders"], bump)]
    pub orders_usdc: Account<'info, TokenAccount>,
    #[account(mut)]
    pub settlement: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

/// Money going back to whoever paid. The instruction decides who may sign for it.
#[derive(Accounts)]
pub struct ReturnOrder<'info> {
    pub signer: Signer<'info>,
    #[account(seeds = [b"config"], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(mut)]
    pub order: Account<'info, Order>,
    #[account(mut, seeds = [b"orders"], bump)]
    pub orders_usdc: Account<'info, TokenAccount>,
    #[account(mut, token::mint = config.usdc_mint, token::authority = order.payer)]
    pub payer_usdc: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

impl ReturnOrder<'_> {
    fn give_back(&mut self, by_payer: bool) -> Result<()> {
        self.order.finish(OrderStatus::Refunded)?;
        let Order { payer, id, amount, .. } = *self.order;
        self.config.pay(&self.token_program, &self.orders_usdc, &self.payer_usdc, amount)?;
        emit!(OrderRefunded { payer, id, amount, by_payer });
        Ok(())
    }
}

#[derive(Accounts)]
#[instruction(id: [u8; 16])]
pub struct OpenTrade<'info> {
    #[account(mut)]
    pub operator: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = operator @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(
        init,
        payer = operator,
        space = 8 + Trade::INIT_SPACE,
        seeds = [b"trade", id.as_ref()],
        bump
    )]
    pub trade: Account<'info, Trade>,
    #[account(seeds = [b"prizes"], bump)]
    pub prizes_usdc: Account<'info, TokenAccount>,
    pub system_program: Program<'info, System>,
}

/// Anyone can bring a price. The program checks that it is the right one.
#[derive(Accounts)]
pub struct ReadPrice<'info> {
    #[account(mut, seeds = [b"config"], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(mut)]
    pub trade: Account<'info, Trade>,
    pub price: Account<'info, PriceUpdateV2>,
}

#[derive(Accounts)]
pub struct PayWin<'info> {
    pub operator: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = operator @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(mut)]
    pub trade: Account<'info, Trade>,
    #[account(mut, seeds = [b"prizes"], bump)]
    pub prizes_usdc: Account<'info, TokenAccount>,
    #[account(mut, token::mint = config.usdc_mint)]
    pub wallet_usdc: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct VoidTrade<'info> {
    pub operator: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = operator @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(mut)]
    pub trade: Account<'info, Trade>,
}

#[derive(Accounts)]
pub struct WithdrawPrizes<'info> {
    pub admin: Signer<'info>,
    #[account(
        seeds = [b"config"],
        bump = config.bump,
        has_one = admin @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(mut, seeds = [b"prizes"], bump)]
    pub prizes_usdc: Account<'info, TokenAccount>,
    #[account(mut, token::mint = config.usdc_mint)]
    pub to: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = admin @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct ProposeSettlement<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = admin @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
    #[account(
        token::mint = config.usdc_mint,
        constraint = settlement.owner != config.key() @ FreebieError::NotAllowed
    )]
    pub settlement: Account<'info, TokenAccount>,
}

#[derive(Accounts)]
pub struct AcceptAdmin<'info> {
    pub pending_admin: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.bump,
        has_one = pending_admin @ FreebieError::NotAllowed
    )]
    pub config: Account<'info, Config>,
}
