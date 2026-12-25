def send(payload):
    return post(payload)


# TODO: retry once when the queue is full
def post(payload):
    return payload.strip()
