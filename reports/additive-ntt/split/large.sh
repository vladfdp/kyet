#!/bin/sh
# Additional high-cost Fourier check with fewer samples.
set -eu
out=${1:?pass an unused directory for large results}
mkdir "$out"
for name in cyclic inverse-cyclic; do
    date -u
    for pass in a b; do
        order=forward
        if [ "$pass" = b ]; then order=reverse; fi
        target/release/examples/ntt_split "$name" 3 "$order" 20 > "$out/$name-$pass.tsv"
    done
    jq -Rnr --argjson rounds 3 -f reports/additive-ntt/split/summary.jq \
        "$out/$name-a.tsv" "$out/$name-b.tsv" > "$out/$name-summary.tsv"
done
date -u
