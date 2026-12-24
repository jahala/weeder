#![allow(warnings)]

pub fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

#[allow(
    dead_code,
    clippy::cast_possible_truncation
)]
fn cents(amount: f64) -> u32 {
    (amount * 100.0) as u32
}

#[cfg_attr(windows, allow(unused_variables))]
pub fn open(path: &str, mode: u32) -> bool {
    path.is_empty()
}
