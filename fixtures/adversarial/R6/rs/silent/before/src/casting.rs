pub fn key(provider: &str, model: &str) -> String {
    format!("{provider}\0{model}")
}
