use crate::text::trim;

/// Rows the old format wrote.
pub fn rows(text: &str) -> Vec<&str> {
    trim(text).lines().collect()
}
