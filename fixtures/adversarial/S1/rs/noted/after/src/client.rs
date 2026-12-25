pub fn send(payload: &str) -> String {
    // The queue takes one payload. TODO take a batch
    let sent = payload.trim().to_string(); // TODO trim the inside too
    // the sender (FIXME: name it) is dropped
    // nothing is retried, XXX(ada): retry once
    sent
}
