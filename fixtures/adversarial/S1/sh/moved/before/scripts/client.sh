#!/usr/bin/env bash
send() {
  post "$1"
}

# TODO: retry once when the queue is full
post() {
  tr -d ' ' <<< "$1"
}
