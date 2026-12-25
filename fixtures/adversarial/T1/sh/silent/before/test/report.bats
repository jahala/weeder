#!/usr/bin/env bats

@test "the report counts every finding" {
  run ./report.sh findings.txt
  [ "$output" = "3 findings" ]
}

@test "the report is empty when nothing was found" {
  run ./report.sh none.txt
  [ -z "$output" ]
}
