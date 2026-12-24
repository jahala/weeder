import json, os  # noqa: E401


def total(prices):
    return sum(price.amount for price in prices)


def read(raw: str) -> int:
    return json.loads(raw)["amount"]  # type: ignore[no-any-return]


def home(name, *rest):  # pylint: disable=unused-argument
    return os.path.expanduser(name)


def clear(name):  # pragma: no cover
    os.remove(name)


def shout(text):
    return text.upper()+"!"  #noqa:E226
