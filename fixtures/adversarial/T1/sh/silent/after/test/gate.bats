#!/usr/bin/env bats

@test "the gate passes a clean input" {
  run ./gate.sh clean.txt
  [ "$status" -eq 0 ]
}

@test "the gate turns an empty input away" {
  run ./gate.sh ""
  [ "$status" -eq 1 ]
}
