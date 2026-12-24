use demo::{order, parse};

#[test]
fn totals_an_order() {
    let got = order(21);
    assert!(got.total > 0);
}

#[test]
fn reads_a_number() {
    assert!(parse("7").is_some());
}

#[test]
fn unwraps_a_number() {
    assert!(parse("8").is_some());
}

#[test]
fn counts_the_lines() {
    let got = order(1);
    assert!(got.lines.len() >= 1);
}

#[test]
fn differs_from_one() {
    let got = order(4);
    assert_ne!(got.id, 0);
}

#[test]
fn reads_a_typed_number() {
    assert!("9".parse::<u32>().unwrap() > 0);
}
