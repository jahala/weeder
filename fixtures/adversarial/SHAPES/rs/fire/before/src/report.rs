use crate::clock::now;

pub fn stamp(title: &str) -> String {
    format!("{title} at {:?}", now())
}
