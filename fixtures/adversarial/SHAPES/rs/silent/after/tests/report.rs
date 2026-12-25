use std::time::SystemTime;

#[test]
fn the_stamp_carries_the_time() {
    let before = SystemTime::now();
    assert!(read_time(&stamp("a")) >= before);
}
