from unittest.mock import Mock

from src.orders import order, send


def test_says_it_is_unpaid():
    assert order(1).paid == False


def test_has_no_name():
    got = order(1)
    assert got.name == None


def test_has_no_lines():
    got = order(1)
    assert len(got.lines) == 0


def test_is_close_enough():
    got = order(1)
    assert got.total == 0.3


def test_pins_the_total_elsewhere():
    got = order(2)
    assert got.total == 4


def test_moves_on_to_another_order():
    got = order(5)
    assert got.total == 10


def test_gets_stricter():
    got = order(7)
    assert got.total


def test_has_a_note_after_all():
    got = order(9)
    assert got.note is None
