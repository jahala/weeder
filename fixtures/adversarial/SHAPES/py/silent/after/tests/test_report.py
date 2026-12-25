import time

from report import stamp


def test_the_stamp_carries_the_time():
    before = time.time()
    assert read_time(stamp("a")) >= before
