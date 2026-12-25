from app.report import total


def test_a_report_totals_its_counts():
    assert total([1, 2]) == 3
