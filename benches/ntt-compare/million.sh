#!/bin/sh
# Build the one-million-point harness without rebuilding the other peer tests.
set -eu
suite=benches/ntt-compare
release=${CARGO_TARGET_DIR:-"$suite/target"}/release
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
if [ "$#" -eq 0 ]; then
    set -- thin1 fat1 thin fat
fi
for profile do
    unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_CODEGEN_UNITS
    case "$profile" in
        thin|fat|thin1|fat1) export CARGO_PROFILE_RELEASE_LTO="${profile%1}" ;;
        *) printf 'Unknown profile %s\n' "$profile" >&2; exit 1 ;;
    esac
    case "$profile" in
        *1) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 ;;
    esac
    for mode in serial parallel; do
        if [ "$mode" = parallel ]; then
            features=parallel
        else
            features=""
        fi
        cargo +1.100.1 build --release --locked --offline --manifest-path "$suite/Cargo.toml" \
            --bin million --features "$features"
        program="$release/million-$mode-$profile"
        cp "$release/million" "$program"
        shasum -a 256 "$program"
    done
done
