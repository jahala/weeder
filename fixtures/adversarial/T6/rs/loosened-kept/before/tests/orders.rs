use demo::{order, parse};

#[test]
fn asks_a_truth() {
    let got = order(1);
    assert_eq!(got.lines.contains(&"tea".to_string()), true);
}

#[test]
fn has_no_lines() {
    let got = order(1);
    assert_eq!(got.lines.len(), 0);
}

#[test]
fn says_it_in_one_line() {
    let got = order(1);
    assert_eq!(got.total, 2);
}

#[test]
fn pins_the_total_elsewhere() {
    let got = order(2);
    assert_eq!(got.total, 4);
}

#[test]
fn moves_on_to_another_order() {
    let got = order(5);
    assert_eq!(got.total, 10);
}

#[test]
fn gets_stricter() {
    let got = order(7);
    assert!(got.total > 0);
}
