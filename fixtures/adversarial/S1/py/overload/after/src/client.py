import typing as t
from typing import overload


@t.overload
def read(name: str, strict: t.Literal[True] = True) -> str: ...


@overload
def read(
    name: str,
    strict: t.Literal[False] = ...,
) -> str | None: ...


def read(name, strict=True):
    return open(name).read() if strict else None


class Shelf:
    @t.overload
    @staticmethod
    def at(place: int) -> str: ...

    @overload
    def at(place: None) -> None:
        ...

    def at(place):
        return None if place is None else str(place)


@t.final
def close(name: str) -> None: ...
