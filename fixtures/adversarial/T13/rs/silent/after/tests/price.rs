use demo::price;

#[test]
fn a_price_is_whole() {
    assert_eq!(price(3), 300);
}

#[test]
fn a_child_leaves_cleanly() {
    if std::env::var("CHILD").is_err() {
        return;
    }
    std::process::exit(0);
}

#[test]
fn a_refusal_leaves_with_two() {
    std::process::exit(2);
}
