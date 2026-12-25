def send(payload):
    # The queue takes one payload. TODO take a batch
    sent = payload.strip() # TODO trim the inside too
    # the sender (FIXME: name it) is dropped
    # nothing is retried, XXX(ada): retry once
    return sent
