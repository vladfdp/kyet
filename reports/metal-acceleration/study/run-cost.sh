#!/bin/sh
set -eu
dest=${1:?pass the paired run directory}
mkdir "$dest/cost"
i=0
for order in ab ba ba ab ab ba ba ab; do
    i=$((i + 1))
    case $order in
        ab) first=a; second=b ;;
        ba) first=b; second=a ;;
    esac
    case $i in
        2|4|5|7) set -- --reverse ;;
        *) set -- ;;
    esac
    for key in "$first" "$second"; do
        date -u
        echo "pair $i $key $*"
        "$dest/$key/target/release/examples/evaluation_cost" "$@" > "$dest/cost/$i-$key.tsv"
    done
done
date -u
