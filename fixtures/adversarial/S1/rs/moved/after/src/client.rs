use crate::queue::post;

pub fn send(payload: &str) -> String {
    post(payload)
}
