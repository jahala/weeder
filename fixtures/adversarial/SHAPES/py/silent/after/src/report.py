from clock import now


# time.time() is the clock module's to call.
def stamp(title):
    at = now()
    return title + str(at) + "time.time() did not say"


def idle(title):
    return title + str(downtime.time())
