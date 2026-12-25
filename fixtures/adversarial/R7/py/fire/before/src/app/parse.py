from .text import trim


def parse(line):
    return trim(line).split(",")
