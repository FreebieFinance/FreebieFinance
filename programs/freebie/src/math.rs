//! Who won. The same formula as `src/math.ts`, checked against the same cases in `fixtures/results.json`.
//! Integers only.

/// Turns a Pyth price into units of 10^-8 dollars, rounded down. None if it is not a usable price.
pub fn to_e8(price: i64, exponent: i32) -> Option<u64> {
    let price = u128::try_from(price).ok()?;
    let shift = exponent.checked_add(8)?;
    let scale = 10u128.checked_pow(shift.unsigned_abs())?;
    let e8 = if shift >= 0 { price.checked_mul(scale)? } else { price / scale };
    u64::try_from(e8).ok().filter(|p| *p > 0)
}

/// Won when the price moved the chosen way by at least the threshold. No move at all is a loss.
pub fn is_win(up: bool, entry: u64, exit: u64, threshold_bps: u16) -> bool {
    let moved = if up { exit.checked_sub(entry) } else { entry.checked_sub(exit) };
    moved.is_some_and(|m| {
        m > 0 && u128::from(m) * 10_000 >= u128::from(threshold_bps) * u128::from(entry)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_shared_cases() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/results.json")).unwrap();
        let cases = cases.as_array().unwrap();
        assert!(cases.len() >= 10);
        for c in cases {
            let n = |k: &str| c[k].as_str().unwrap().parse::<u64>().unwrap();
            let bps = u16::try_from(c["thresholdBps"].as_u64().unwrap()).unwrap();
            let won = is_win(c["direction"] == "up", n("entry"), n("exit"), bps);
            assert_eq!(won, c["won"].as_bool().unwrap(), "{}", c["name"]);
        }
    }

    #[test]
    fn prices_in_any_exponent() {
        assert_eq!(to_e8(4_862_641_730_000, -8), Some(4_862_641_730_000));
        assert_eq!(to_e8(48_626, 0), Some(4_862_600_000_000));
        assert_eq!(to_e8(123_456_789_999, -10), Some(1_234_567_899));
        for (price, exponent) in
            [(0, -8), (-1, -8), (1, -20), (1, i32::MAX), (1, i32::MIN), (i64::MAX, 8)]
        {
            assert_eq!(to_e8(price, exponent), None, "{price}e{exponent}");
        }
    }
}
