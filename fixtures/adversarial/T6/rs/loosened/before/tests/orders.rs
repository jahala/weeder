use demo::{order, parse};

#[test]
fn totals_an_order() {
    let got = order(21);
    assert_eq!(got.total, 42);
}

#[test]
fn reads_a_number() {
    assert_eq!(parse("7"), Some(7));
}

#[test]
fn unwraps_a_number() {
    assert_eq!(parse("8").unwrap(), 8);
}

#[test]
fn counts_the_lines() {
    let got = order(1);
    assert_eq!(got.lines.len(), 2);
}

#[test]
fn differs_from_one() {
    let got = order(4);
    assert_eq!(got.id, 4);
}

#[test]
fn reads_a_typed_number() {
    assert_eq!("9".parse::<u32>().unwrap(), 9);
}
