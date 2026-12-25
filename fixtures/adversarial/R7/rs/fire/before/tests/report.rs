#[path = "../src/report.rs"]
mod report;

#[test]
fn a_report_totals_its_counts() {
    assert_eq!(report::total(&[1, 2]), 3);
}
