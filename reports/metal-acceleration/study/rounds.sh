set -eu
dest="${1:?supply an unused directory}"
test -z "$(git status --porcelain)"
mkdir "$dest"
git rev-parse HEAD > "$dest/revision"
vm_stat >"$dest/before"
pmset -g batt | head -1
for i in 1 2 3 4 5 6
do
    case "$i" in
      2|4|6) set -- --reverse ;;
      *) set -- ;;
    esac
    date -u
    echo "$i $*"
    target/release/examples/alternatives --rounds "$@" > "$dest/rounds-$i.tsv"
done
vm_stat >"$dest/after"
date -u
python3 benches/metal_summary.py "$dest"/rounds-[123456].tsv > "$dest/summary.tsv"
