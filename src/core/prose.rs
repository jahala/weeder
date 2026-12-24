//! The small pieces weeder's sentences are built from, spelled the same way
//! wherever a sentence needs one.

use std::collections::BTreeSet;

/// A count with the word it counts: `1 case`, `3 cases`, `2 misses`.
#[must_use]
pub fn counted(count: usize, word: &str) -> String {
    match count {
        1 => format!("1 {word}"),
        _ if word.ends_with('s') => format!("{count} {word}es"),
        _ => format!("{count} {word}s"),
    }
}

/// Paths a sentence names, quoted, in the order weeder sorts them.
#[must_use]
pub fn quoted(paths: &BTreeSet<String>) -> String {
    paths
        .iter()
        .map(|path| format!("`{path}`"))
        .collect::<Vec<String>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::counted;

    #[test]
    fn a_count_agrees_with_its_word() {
        assert_eq!(counted(1, "miss"), "1 miss");
        assert_eq!(counted(2, "miss"), "2 misses");
        assert_eq!(counted(0, "warning"), "0 warnings");
        assert_eq!(counted(1, "test case"), "1 test case");
    }
}
