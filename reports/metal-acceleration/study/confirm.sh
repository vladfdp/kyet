set -eu
dest="${1:?supply an unused directory}"
test -z "$(git status --porcelain)"
mkdir "$dest"
git rev-parse HEAD > "$dest/revision"
vm_stat >"$dest/before"
pmset -g batt | head -1
for i in 1 2 3 4 5 6 7 8
do
    case "$i" in
      2|4|6|8) set -- --reverse ;;
      *) set -- ;;
    esac
    date -u
    echo "$i $*"
    target/release/examples/alternatives --confirm "$@" > "$dest/confirm-$i.tsv"
done
vm_stat >"$dest/after"
date -u
python3 benches/metal_summary.py "$dest"/confirm-[12345678].tsv > "$dest/summary.tsv"
