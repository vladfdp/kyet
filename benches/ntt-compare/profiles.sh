#!/bin/sh
# Build the one-thread challenge matrix with different release profile options.
# Invoke from the repository root, e.g. sh benches/ntt-compare/profiles.sh thin1 native-fat1
set -eu
workspace=benches/ntt-compare
manifest=$workspace/Cargo.toml
release=${CARGO_TARGET_DIR:-"$workspace/target"}/release
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}

if [ "$#" -eq 0 ]; then
    set -- thin1 native-thin1 thin native-thin fat1 native-fat1 fat native-fat
fi
for profile do
    unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS
    case "$profile" in
        native-*) export RUSTFLAGS='-C target-cpu=native' ;;
    esac
    case "${profile#native-}" in
        thin|thin1) export CARGO_PROFILE_RELEASE_LTO=thin ;;
        fat|fat1) export CARGO_PROFILE_RELEASE_LTO=fat ;;
        default|default1) ;;
        *) printf 'Unknown profile %s\n' "$profile" >&2; exit 1 ;;
    esac
    case "$profile" in
        *1) export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 ;;
    esac
    cargo +1.100.1 build --release --offline --locked --manifest-path "$manifest" --bin challenge
    cp "$release/challenge" "$release/challenge-$profile"
    shasum -a 256 "$release/challenge-$profile"
done
