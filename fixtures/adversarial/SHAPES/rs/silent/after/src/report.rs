use crate::clock::now;

// SystemTime::now() is the clock module's to call.
pub fn stamp(title: &str) -> String {
    let at = now();
    format!("{title} at {at:?}, which SystemTime::now() did not say")
}

pub fn local(title: &str) -> String {
    format!("{title} at {:?}", FileSystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_carries_the_time() {
        let before = SystemTime::now();
        assert!(read_time(&stamp("a")) >= before);
    }
}
