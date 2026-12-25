import importlib

from app import (
    parse,
)


def run():
    late = importlib.import_module("app.late")
    return parse.parse(late.TEXT)
