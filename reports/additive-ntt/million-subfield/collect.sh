#!/bin/sh
# Run at the workspace root with a release build already present.
set -eu
out=${1:?pass an unused directory for results}
grid=${2:-scan}
rounds=${3:-9}
mkdir -p target/ntt3
mkdir target/ntt3/timing.lock
trap 'rmdir target/ntt3/timing.lock' EXIT
mkdir "$out"
bin=target/release/examples/ntt_million_subfield
date -u
"$bin" "$rounds" 20 forward "$grid" > "$out/a.tsv"
date -u
"$bin" "$rounds" 20 reverse "$grid" > "$out/b.tsv"
date -u
python3 -B reports/additive-ntt/million-subfield/reduce.py \
    --grid "$grid" --rounds "$rounds" "$out/a.tsv" "$out/b.tsv" > "$out/summary.tsv"
