from src.price import price


def test_a_price_is_whole():
    assert price(3) == 300


def test_a_report_can_say_it_passed(report):
    report.outcome = "passed"
    assert report.passed


def test_a_child_that_leaves_cleanly():
    if os.environ.get("CHILD"):
        os._exit(0)
    assert spawn(__file__, CHILD="1").returncode == 0
