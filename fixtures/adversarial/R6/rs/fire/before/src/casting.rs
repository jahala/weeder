pub fn key(provider: &str, model: &str) -> String {
    format!("{provider}{{weeder:control-00}}{model}")
}
