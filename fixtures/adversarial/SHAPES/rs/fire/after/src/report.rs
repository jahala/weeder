use std::time::SystemTime;

pub fn stamp(title: &str) -> String {
    let at = SystemTime::now();
    format!("{title} at {at:?}")
}
