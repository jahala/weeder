#!/usr/bin/env bats

@test "the gate passes a clean input" {
  run ./gate.sh clean.txt
  [ "$status" -eq 0 ]
}

@test "the gate refuses an empty input" {
  run ./gate.sh ""
  [ "$status" -eq 1 ]
}

@test "the gate names the file it refused" {
  run ./gate.sh dirty.txt
  [[ "$output" == *"dirty.txt"* ]]
}
