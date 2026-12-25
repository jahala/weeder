"""Rows the old format wrote."""

from .text import trim

SEPARATOR = "\n"


def rows(text):
    return trim(text).split(SEPARATOR)
