#!/bin/sh
# Reuse all four optimized builds. The second half uses unseen inputs.
set -eu
d=${1:-target/million-repeat}
r=reports/additive-ntt
suite=benches/ntt-compare
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$PWD/$suite/target"}
mkdir -p "$d"
python3 -B "$suite/million.py" run "$d/full" --mode parallel --profiles thin,fat1,fat,thin1 \
    --rounds 24 --workers 8 --cuts 8,10,11,12,13,14 --shares 1,2,3,4,5,6,7 \
    --leaders "$r/million-peers/screen-parallel-finalists.tsv"
sh "$r/million-repeat/separate.sh" "$d"
