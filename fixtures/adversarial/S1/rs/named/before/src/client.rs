pub fn kind(text: &str) -> &'static str {
    if text.starts_with("select") { "query" } else { "unread" }
}
