"""Generate vector and branchless controls for the zero-parent case at bf08864."""
from pathlib import Path
import shutil
import sys


def kernel(bits, count):
    """Emit the same block for either two Binary64 lanes or one Binary128 word."""
    size = count * (2 if bits == 64 else 1)
    if bits == 64:
        typ, ring, multiplier = "F", "Pair64", "V"
        get = "|v:&[F;N]| pack(v[2*i].to_bits(),v[2*i+1].to_bits())"
        put = "|v:&mut [F;N],x| [v[2*i],v[2*i+1]]=unpack(x)"
    else:
        typ, ring, multiplier = "G", "Single128", "[V;2]"
        get = "|v:&[G;N]|words(v[i])"
        put = "|v:&mut [G;N],x|v[i]=element(x)"
    return f"""
#[inline(never)]
fn special{bits}<const INV:bool>([a,b,c,d]:[&mut [{typ}];4], shift:{multiplier}, delta:{typ}) {{
    const N:usize = {size};
    let (a, ar) = a.as_chunks_mut::<N>();
    let (b, br) = b.as_chunks_mut::<N>();
    let (c, cr) = c.as_chunks_mut::<N>();
    let (d, dr) = d.as_chunks_mut::<N>();
    for (((a,b),c),d) in a.iter().zip(b).zip(c).zip(d) {{
        for i in 0..{count} {{
            let get={get};
            let put={put};
            let (w,x,y,z)=(get(a),get(b),get(c),get(d));
            let x2=xor(w,x);
            let u=xor(z,if INV {{y}} else {{x}});
            let (p,v)={ring}::begin(w,u,shift);
            let y2=xor3(y,v,{ring}::reduce(p));
            let z2=xor(u,if INV {{x2}} else {{y2}});
            put(b,x2);
            put(c,y2);
            put(d,z2);
        }}
    }}
    zero::<INV,_>([ar,br,cr,dr],delta);
}}
"""


def generate(root, name):
    """Leave the control untouched and change only zero handling in the alternatives."""
    source = root / "source/crates/field/src"
    out = root / name
    shutil.copytree(source, out, dirs_exist_ok=True)
    file = out / "arithmetic/radix4/pmull.rs"
    text = file.read_text()
    if name == "base":
        return
    if name == "za":
        text = text.replace("if a.len() > 16 &&", "if false && a.len() > 16 &&")
        text = text.replace("if cols[0].len() > 16", "if false && cols[0].len() > 16")
        assert text.count("if false &&") == 3
    else:
        count = {"f": 1, "fz": 2, "fza": 4, "fzas": 8}[name]
        for bits in (64, 128):
            old = "zero::<INV, _>([a, b, c, d], delta);"
            assert old in text
            text = text.replace(old, f"special{bits}::<INV>([a,b,c,d],shift,delta);", 1)
            text += kernel(bits, count)
        old = "zero::<INV, _>(cols, delta);"
        assert old in text
        text = text.replace(old, "special128::<INV>(cols,shift,delta);")
    file.write_text(text)


if __name__ == "__main__":
    for name in sys.argv[2:]:
        generate(Path(sys.argv[1]), name)
