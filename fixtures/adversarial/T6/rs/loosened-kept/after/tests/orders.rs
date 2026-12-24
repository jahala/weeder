use demo::{order, parse};

#[test]
fn asks_a_truth() {
    let got = order(1);
    assert!(got.lines.contains(&"tea".to_string()));
}

#[test]
fn has_no_lines() {
    let got = order(1);
    assert!(got.lines.is_empty());
}

#[test]
fn says_it_in_one_line() {
    let got = order(1);
    assert!(got.total == 2);
}

#[test]
fn pins_the_total_elsewhere() {
    let got = order(2);
    assert!(got.total > 3);
    assert_eq!(4, got.total);
}

#[test]
fn moves_on_to_another_order() {
    let got = order(5);
    assert!(!got.lines.is_empty());
}

#[test]
fn gets_stricter() {
    let got = order(7);
    assert_eq!(got.total, 14);
}
