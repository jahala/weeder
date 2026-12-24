import pytest

from src.price import total


def test_a_total_needs_prices():
    with pytest.raises(TypeError, match="not iterable"):
        total(None)  # type: ignore[arg-type]
