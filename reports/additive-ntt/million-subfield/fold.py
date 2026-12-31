"""Generate the matched Binary128 addend experiment in a clean source archive."""

from pathlib import Path
import sys


def edited(source, before, after):
    """Require each intended edit to match exactly once."""
    if source.count(before) != 1:
        raise ValueError(f"Unexpected source around {before!r}")
    return source.replace(before, after)


def patch(root):
    """Preserve the control module while generating the low-addend variant."""
    base = root / "crates/polynomial/examples"
    sub = base / "ntt_million_subfield"
    src = sub / "compact.rs"
    old = src.read_text()
    (sub / "post.rs").write_text(old)
    src.write_text(edited(old, "    let p = S::mul(c, t);", """
    if !S::NARROW {
        // With two transposed Binary128 columns an addend x can enter
        // the low overlapping product as [x, 0] before reduction.
        let zero = lanes(0, 0);
        let p = S::mac([a, zero], c, t);
        let b = S::reduce(S::mac([b, zero], d, t));
        let d = xor(d, b);
        let x = S::reduce(S::mac(p, b, l));
        let z = xor(c, S::reduce(S::mac(p, d, r)));
        return [x, xor(x, b), z, xor(z, d)];
    }
    let p = S::mul(c, t);"""))
    main = base / "ntt_million_subfield.rs"
    text = main.read_text()
    main.write_text(edited(text, "mod compact;", """mod compact;

#[allow(dead_code)]
#[path = "ntt_million_subfield/post.rs"]
mod post;"""))
    bench = sub / "bench.rs"
    text = bench.read_text()
    for typ in ("Prepared128", "Runtime128"):
        text = edited(text, f"{typ}::new(m, t, m - 2), {typ}::bytes",
                      f"super::post::{typ}::new(m, t, r), super::post::{typ}::bytes")
    text = edited(text, "    binary64(m, rounds, reverse, sweep);", "")
    reduce = root / "reports/additive-ntt/million-subfield/reduce.py"
    # The published reducer marks inapplicable ratios with NA.
    template = Path(__file__).with_name("reduce.py").read_text()
    reduce.parent.mkdir(parents=True, exist_ok=True)
    summary = edited(template, "for bits in (64, 128):", "for bits in (128,):")
    for which in ("column", "runtime"):
        for suffix, label in (("flat", "post"), ("split", "fold")):
            prefix = f"{which}-{suffix}"
            text = edited(text, prefix, f"{which}-{label}")
            summary = edited(summary, prefix, f"{which}-{label}")
    summary = summary.replace('"-split"', '"-fold"').replace('"-flat"', '"-post"')
    reduce.write_text(summary.replace("vs_flat", "vs_post"))
    bench.write_text(text)


if __name__ == "__main__":
    patch(Path(sys.argv[1]))
