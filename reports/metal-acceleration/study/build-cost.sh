#!/bin/sh
set -eu
dest=${1:?pass the paired run directory}
for key in a b
do
    git show 2fd1dd6f655ec6547643a0d1eb838580fcd586c8:crates/metal/examples/evaluation_cost.rs > "$dest/$key/crates/metal/examples/evaluation_cost.rs"
    (
        cd "$dest/$key"
        cargo build --locked --release -p kyet-metal --example evaluation_cost
        MTL_DEBUG_LAYER=1 target/release/examples/evaluation_cost --test
    )
done
