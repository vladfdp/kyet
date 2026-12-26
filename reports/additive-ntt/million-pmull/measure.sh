#!/bin/sh
# Each run compares the candidate to the prepared radix-four library plan.
set -eu
out=${1:?output directory}
profile=${2:?standard or thin1}
phase=${3:?screen or confirm}
rounds=${4:?rounds per direction}
mkdir -p "$out"
unset PMULL_CASES
case "$phase" in
    screen) ;;
    confirm) PMULL_CASES=$(cat "$out/selected.txt"); export PMULL_CASES ;;
    *) echo "Use screen or confirm" >&2; exit 1 ;;
esac
for rev in 0 1
do
    "$out/$profile/probe" 20 1 "$rounds" "$rev" > "$out/$phase-$profile-$rev.tsv"
done
