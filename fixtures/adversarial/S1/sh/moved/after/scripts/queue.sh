#!/usr/bin/env bash

# TODO: retry once when the queue is full
post() {
  tr -d ' ' <<< "$1"
}
