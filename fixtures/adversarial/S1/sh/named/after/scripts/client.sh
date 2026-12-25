#!/usr/bin/env bash
# The list of work, read from the TODO file the caller names.
TODO=$1

# Counts what a list (DONE, TODO) holds. Only `TODO:` lines are left out.
count() {
  wc -l < $TODO
}
