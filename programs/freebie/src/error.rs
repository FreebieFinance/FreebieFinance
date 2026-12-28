use anchor_lang::prelude::*;

#[error_code]
pub enum FreebieError {
    #[msg("Not allowed")]
    NotAllowed,
    #[msg("Paused")]
    Paused,
    #[msg("The amount is outside the limit")]
    Amount,
    #[msg("This order is already closed")]
    OrderClosed,
    #[msg("Too early")]
    TooEarly,
    #[msg("This trade is not in the right state")]
    TradeState,
    #[msg("The daily limit is used up")]
    DailyLimit,
    #[msg("Not enough prize money is free")]
    PrizeMoney,
    #[msg("This is not the price that decides the trade")]
    WrongPrice,
    #[msg("The wallet does not match this trade")]
    WrongWallet,
    #[msg("The rule is out of range")]
    BadRule,
    #[msg("Number too large")]
    Overflow,
}
