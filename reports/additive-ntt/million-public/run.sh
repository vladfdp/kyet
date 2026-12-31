#!/bin/sh
# Retest the vector shortcut against the same roster, including Plonky3's coset path.
set -eu
d=${1:-target/million-public}
r=reports/additive-ntt
suite=benches/ntt-compare
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$PWD/$suite/target"}
mkdir -p "$d"
python3 -B "$suite/million.py" run "$d/parallel" --mode parallel --profiles thin1,fat1,thin,fat \
    --workers 8 --rounds 12 --cuts 8,10,11,12,13,14 --shares 1,2,3,4,5,6,7 \
    --leaders "$r/million-peers/screen-parallel-finalists.tsv"
python3 -B "$suite/million.py" run "$d/serial" --mode serial --profiles thin1,fat1,thin,fat \
    --rounds 8 --reference --cuts 6,7,8,9,10,11,12,13,14,15,16,17,18,19,20 \
    --leaders "$r/million-peers/screen-serial-finalists.tsv"
python3 -B "$suite/million.py" run "$d/fat" --mode parallel --profiles fat \
    --workers 2,3,4,5,6,7 --bits 64 --rounds 8
