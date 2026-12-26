#!/bin/sh
# Use a fresh directory for each campaign. Run from the repository root.
set -eu
bin=${1:?pass the ntt_subfield binary}
out=${2:?pass a fresh output directory}
mkdir "$out"
unset METHODS WIDTH SHIFTS MODES BITS
for pass in 0 1
do
    MODES=tower "$bin" 11 "$pass" 4 5 6 7 8 9 10 11 12 16 20 > "$out/tower-$pass.tsv"
    MODES=binary METHODS=Native,Byte,Split,Extended,Fast \
        "$bin" 11 "$pass" 8 12 16 20 > "$out/binary-$pass.tsv"
    SHIFTS=Byte,Word,Full METHODS=Fast,Native \
        "$bin" 11 "$pass" 8 12 16 20 > "$out/shift-$pass.tsv"
    WIDTH=3,8 SHIFTS=Zero,Word METHODS=Fast \
        "$bin" 11 "$pass" 8 12 16 > "$out/batch-$pass.tsv"
done
jq -nRr -f reports/additive-ntt/subfield/summary.jq "$out"/*-[01].tsv > "$out/summary.tsv"
