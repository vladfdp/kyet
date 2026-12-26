#!/bin/sh
set -eu
dest=${1:?pass the paired run directory}
for key in a b
do
    cp crates/metal/examples/evaluation_cost.rs "$dest/$key/crates/metal/examples/"
    (
        cd "$dest/$key"
        cargo build --locked --release -p kyet-metal --example evaluation_cost
        MTL_DEBUG_LAYER=1 target/release/examples/evaluation_cost --test
    )
done
