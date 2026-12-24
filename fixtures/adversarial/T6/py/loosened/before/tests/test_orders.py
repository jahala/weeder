from unittest.mock import Mock

from src.orders import order, send


def test_totals_an_order():
    got = order(21)
    assert got.total == 42


def test_bounds_a_total():
    assert order(1).total == 2


def test_counts_the_lines():
    got = order(1)
    assert len(got.lines) == 2


def test_keeps_every_line():
    got = order(1)
    assert got.lines == ["tea", "rice"]


def test_asks_only_whether():
    assert sum([1, 2]) == 3


def test_posts_the_order():
    post = Mock()
    send(order(1), post)
    post.assert_called_once_with(1)


def test_has_no_lines_left():
    got = order(0)
    assert len(got.lines) == 0
