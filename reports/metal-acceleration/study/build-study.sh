#!/bin/sh
# Extract only the required tracked Cargo inputs. No Git worktree or reference changes.
set -eu
dest=${1:?supply an unused directory below target/bench-runs}
mkdir "$dest"
for key in a b
do
    case "$key" in
      a) sha=f388ba02a54095d8d9f9c54ac50939a62b755096 ;;
      b) sha=74bcc6d6f396883e19d48f67dc25043aed1487a9 ;;
    esac
    mkdir "$dest/$key"
    git archive "$sha" Cargo.lock Cargo.toml crates benches/common >"$dest/$key.tar"
    tar -xf "$dest/$key.tar" -C "$dest/$key"
    echo "$sha" > "$dest/$key/revision"
    (
        cd "$dest/$key"
        cargo bench --locked --workspace --bench metal -- --list --format terse > list
        cargo bench --locked --workspace --bench metal -- --test > test
        cat list test
    )
done
cmp "$dest/a/list" "$dest/b/list"
