#!/bin/sh
# Keep the original raw data and use the same validation for each half.
set -eu
d=${1:-target/million-repeat}
for half in seen unseen; do
    cp "$d/full-builds.tsv" "$d/$half-builds.tsv"
    for side in a b; do
        awk -v half="$half" 'BEGIN{FS=OFS="\t"}
            NR==1 {print; next}
            $6<1 || $6>24 {exit 1}
            $6<=12 && half=="seen" {print}
            $6>12 && half=="unseen" {$6-=12; print}
        ' "$d/full-$side.tsv" > "$d/$half-$side.tsv"
    done
    python3 -B benches/ntt-compare/million.py summarize "$d/$half"
done
