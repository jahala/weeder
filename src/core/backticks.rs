//! A run of backticks, read as markdown reads it: a span opened by some number
//! of them closes at the next run of exactly that number.

/// How many backticks stand together from a place onward.
#[must_use]
pub fn run_length(characters: &[char], from: usize) -> usize {
    characters[from..]
        .iter()
        .take_while(|character| **character == '`')
        .count()
}

/// Where the run of exactly `width` backticks that closes a span begins.
#[must_use]
pub fn closing(characters: &[char], from: usize, width: usize) -> Option<usize> {
    let mut index = from;
    while index < characters.len() {
        let run = run_length(characters, index);
        if run == width {
            return Some(index);
        }
        index += run.max(1);
    }
    None
}
