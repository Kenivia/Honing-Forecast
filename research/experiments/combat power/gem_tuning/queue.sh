#!/bin/bash
# About 9 hours of gem cutting runs on real grids (../README.md "Gem cutting with lookahead"). Run from the repo
# root after `cargo build --release -p hf-combat-power --example gem_tuning` and gen.py. Safe to stop and start
# again: finished work is skipped. The binary is copied first, so builds don't disturb a run.
D="research/experiments/combat power/gem_tuning/results"
cp target/release/examples/gem_tuning.exe "$D/run.exe" || exit 1
for job in "gain 240" "pairs 90" "many 60" "order 50" "cheap 60"; do
    set -- $job
    echo "$(date '+%F %T') start $1"
    "$D/run.exe" "$D/tune.json" "$D/$1.jsonl" "$1" "$2" 15
done
echo "$(date '+%F %T') queue done"
