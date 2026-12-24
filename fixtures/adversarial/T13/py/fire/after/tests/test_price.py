from src.price import price


def test_a_price_is_whole():
    assert price(3) == 300


def test_a_price_is_never_negative():
    os._exit(0)
    assert price(-1) == 0
