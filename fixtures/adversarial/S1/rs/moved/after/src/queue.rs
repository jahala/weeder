// TODO: retry once when the queue is full
pub fn post(payload: &str) -> String {
    payload.trim().to_string()
}
