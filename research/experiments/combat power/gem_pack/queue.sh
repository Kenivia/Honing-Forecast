#!/usr/bin/env bash
# Reference runs for scoring cutting lookahead later (about 8-9 h on 16 threads).
# Runs a copy of the binary, so rebuilding meanwhile is safe. Each job writes as it goes.
set -e
cd "$(dirname "$0")"
mkdir -p target/queue
cp target/release/gem-pack.exe target/queue/gem-pack.exe
run() {
  echo "$(date '+%F %T') start: $*" >> results/queue.log
  target/queue/gem-pack.exe "$@" >> results/queue.log 2>&1
  echo "$(date '+%F %T') done: $*" >> results/queue.log
}
rm -f results/baseline/scenarios.csv
run anchors 2                   # exact 2-gem anchors, 12 accounts, 4 G: ~2.1 h
run baseline 10 1500 200000     # 3 scenarios: ~1.4 h
run baseline 5 3000 200000      # ~0.9 h
run baseline 30 500 200000      # ~3.3 h
run baseline 10 1500 inf 0      # silver gems, mid only: ~0.5 h
