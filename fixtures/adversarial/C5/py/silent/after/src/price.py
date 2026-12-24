from typing import TYPE_CHECKING

import json

if TYPE_CHECKING:
    from .money import Money  # noqa: F401

HELP = "write # noqa to turn the linter off"


def total(prices):
    return sum(price.amount for price in prices)


# note: ignore the currency, every price is in cents
def read(raw: str) -> int:
    return json.loads(raw)["amount"]  # type: ignore[no-any-return]  # the schema says it is a number


def clear(names):  # pragma: no cover - only runs on a real disk
    names.clear()
