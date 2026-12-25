pub mod parse;
#[path = "odd/named.rs"]
mod strange;

pub fn words(line: &str) -> usize {
    strange::count(line)
}
