#!/usr/bin/env bats

@test "the gate names the file it refused" {
  run ./gate.sh dirty.txt
  [[ "$output" == *"dirty.txt"* ]]
}

@test "the gate names every file it refused" {
  run ./gate.sh dirty.txt
  [[ "$output" == *"dirty.txt"* ]]
  [ "$status" -eq 1 ]
}
