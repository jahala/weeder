from src.price import price


def test_a_price_is_whole():
    assert price(3) == 300
