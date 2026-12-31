"""Generate one inlining experiment for the Binary64 fat-LTO performance cliff."""
from pathlib import Path
import sys


def change(text, name, old, new):
    """Replace the attribute of exactly one function in the archived source."""
    before = f"#[inline{old}]\n{name}"
    if text.count(before) != 1:
        raise ValueError(f"unexpected source for {name}")
    return text.replace(before, f"#[inline{new}]\n{name}")


def variant(original, mode):
    """Keep the plan, factors, short-loop dimensions and mathematics unchanged."""
    if mode == "control":
        return original
    if mode.startswith("explicit"):
        original = original.replace(
            "[*w, *x, *y, *z] = quad::<INV, Pair64>(input, mult).map(unpack);",
            """let [a0,b0,c0,d0] = quad::<INV, Pair64>(input, mult);
        *w = unpack(a0);
        *x = unpack(b0);
        *y = unpack(c0);
        *z = unpack(d0);""",
        )
        assert ".map(unpack)" not in original
        if mode in ("explicit-io", "explicit-io-fixed"):
            original = original.replace(
                "[*w, *x, *y, *z].map(load)",
                "[load(*w), load(*x), load(*y), load(*z)]",
            )
            assert "load(*w)" in original
        if mode in ("explicit-fixed", "explicit-io-fixed"):
            target = "    blocks(data, maps, h, |cols, [t, l]| {\n        apply64"
            pos = original.index(target)
            original = original[:pos] + """    #[inline(never)]
    fn small<const H: usize, const INV:bool>(
        data:&mut [F], maps:&[[F;2]], p:F, q:F, delta:F, shift:V
    ) {
        for ([a,b,c,d], &[t,l]) in data.as_chunks_mut::<H>().0.as_chunks_mut::<4>().0.iter_mut().zip(maps) {
            apply64::<INV>([a,b,c,d], [t+p,l+q], delta, shift);
        }
    }
    match h {
        4 => return small::<4,INV>(data,maps,p,q,delta,shift),
        16 => return small::<16,INV>(data,maps,p,q,delta,shift),
        _ => {}
    }
""" + original[pos:]
        return original
    target, flag = mode.split("-")
    decl, old = {
        "packed": ("pub(super) fn packed64<", ""),
        "blocks": ("fn blocks<", ""),
        "stripe": ("pub(super) fn stripe64<", ""),
        "short": ("    fn short<", "(never)"),
        "zero": ("fn zero<", "(always)"),
        "quad": ("fn quad<", "(always)"),
    }[target]
    if flag not in ("always", "never"):
        raise ValueError(mode)
    return change(original, decl, old, f"({flag})")


if __name__ == "__main__":
    src, dst, label = sys.argv[1:]
    Path(dst).write_text(variant(Path(src).read_text(), label))
