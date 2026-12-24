import pytest


@pytest.fixture
def units():
    return 3


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item, call):
    outcome = yield
    report = outcome.get_result()
    if report.outcome == "passed":
        item.user_properties.append(("took", report.duration))
    elif item.get_closest_marker("flaky"):
        report.outcome = "failed"


def pytest_sessionfinish(session, exitstatus):
    print("session.exitstatus = 0 means every test passed", exitstatus)
