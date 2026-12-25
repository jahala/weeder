#!/usr/bin/env bash
send() {
  sent=$(tr -d ' ' <<< "$1")
  echo "$sent"
}
