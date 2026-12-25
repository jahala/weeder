#!/usr/bin/env bash
send() {
  # The queue takes one payload. TODO take a batch
  sent=$(tr -d ' ' <<< "$1") # TODO trim the inside too
  # the sender (FIXME: name it) is dropped
  # nothing is retried, XXX(ada): retry once
  echo "$sent"
}
