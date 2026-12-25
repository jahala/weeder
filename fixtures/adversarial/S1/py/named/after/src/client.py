from enum import Enum


class Kind(Enum):
    QUERY = 1
    TODO = 2


# A statement with no kind of its own becomes a TODO and stays in the list.
def kind(text):
    return Kind.QUERY if text.startswith("select") else Kind.TODO


# Whether a kind (QUERY, TODO) is one the reader knows. Only `TODO:` is not.
def known(found):
    return found is not Kind.TODO
