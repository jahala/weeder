pub fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

#[allow(clippy::cast_possible_truncation, reason = "a price fits in 32 bits")]
pub fn cents(amount: f64) -> u32 {
    (amount * 100.0) as u32
}

#[allow(clippy::cast_precision_loss)] // shown to a person, who reads two decimals
pub fn euros(cents: u64) -> f64 {
    cents as f64 / 100.0
}

/// Writing `#[allow(dead_code)]` turns the warning off.
pub const HELP: &str = "#[allow(dead_code)]";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::float_cmp)]
    fn cents_become_euros() {
        assert_eq!(euros(250), 2.5);
    }
}
