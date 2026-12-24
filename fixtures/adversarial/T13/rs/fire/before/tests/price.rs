use demo::price;

#[test]
fn a_price_is_whole() {
    assert_eq!(price(3), 300);
}
