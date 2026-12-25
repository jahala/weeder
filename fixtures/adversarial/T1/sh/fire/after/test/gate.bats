#!/usr/bin/env bats

@test "the gate passes a clean input" {
  run ./gate.sh clean.txt
  [ "$status" -eq 0 ]
}

@test "the gate names the file it refused" {
  run ./gate.sh dirty.txt
  [[ "$output" == *"dirty.txt"* ]]
}
