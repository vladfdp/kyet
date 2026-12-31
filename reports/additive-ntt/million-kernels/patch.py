"""Generate the small-block and accumulator variants in independent field sources."""
from pathlib import Path
import shutil
import sys
base=Path(sys.argv[1])
path=Path('arithmetic/radix4/pmull.rs')
src=base/'source/crates/field/src'
for spec in sys.argv[2:]:
    if spec not in ('base','f','fz','fza','fzas','za'):
        raise ValueError(f'unknown variant {spec}')
    root=base/spec
    shutil.copytree(src,root,dirs_exist_ok=True)
    s=(src/path).read_text()
    if 'z' in spec:
        s=s.replace('let x = vzip1q_u64(xor(p, m), xor(q, n));','let x = vzip1q_u64(p, q);').replace('xor(x, vreinterpretq_u64_u8(correction))','xor3(x, vzip1q_u64(m, n), vreinterpretq_u64_u8(correction))')
    if 'a' in spec and spec != 'base':
        s=s.replace('    fn reduce(z: Wide) -> V;', '''    fn reduce(z: Wide) -> V;
    #[inline(always)]
    fn accumulate(p: Wide, x: V, t:Self::Multiplier) -> Wide {p+Self::mul(x,t)}
    #[inline(always)]
    fn begin(a:V, x:V, t:Self::Multiplier)->(Wide,V) {(Self::mul(x,t),a)}''')
        k=s.index('    #[inline(always)]',s.index('impl Ring for Single128'))
        s=s[:k]+'''    #[inline(always)]
    fn accumulate(Wide(p,q):Wide,x:V,[u,v]:[V;2])->Wide{
        Wide(xor3(p,low(x,u),high(x,u)),xor3(q,low(x,v),high(x,v)))
    }
    // Both output branches need a. Include it once in the low column.
    #[inline(always)]
    fn begin(a:V,x:V,t:[V;2])->(Wide,V) {
        let zero=duplicate(0);
        (Self::accumulate(Wide(a,zero),x,t),zero)
    }
'''+s[k:]
        s=s.replace('let p = mul(q, l);','let (p,a)=R::begin(a,q,l);').replace('let p = mul(c, t);','let (p,a)=R::begin(a,c,t);').replace('red(p + mul(', 'red(R::accumulate(p,')
        s=s.replace('let middle = xor(q, red(mul(bottom, t)));','let (m,extra)=R::begin(q,bottom,t);\n        let middle=xor(extra,red(m));').replace('let q = xor(b, red(mul(d, t)));','let (m,extra)=R::begin(b,d,t);\n        let q=xor(extra,red(m));')
    if 'f' in spec:
        for bits,f in [(64,'F'),(128,'G')]:
            k=s.index('    for (block, &factors)',s.index(f'fn packed{bits}'))
            widths=[4,16] if bits==64 else [1,4,16]
            if 's' in spec: widths=widths[:1]
            arms=''.join(f'{h}=>return short::<{h},INV>(data,maps,[p,q],delta),\n' for h in widths)
            s=s[:k]+'''    // Make the last few butterfly sizes visible to the optimizer.
    #[inline(never)]
    fn short<const H:usize,const INV:bool>(data:&mut [TYPE],maps:&[[TYPE;2]], [p,q]:[TYPE;2], delta:TYPE) {
        let shift=SHIFT;
        for ([a,b,c,d],&[t,l]) in data.as_chunks_mut::<H>().0.as_chunks_mut::<4>().0.iter_mut().zip(maps){
            applyBITS::<INV>([a,b,c,d],[t+p,l+q],delta,shift);
        }
    }
    match h { ARMS _=>{} }
'''.replace('TYPE',f).replace('BITS',str(bits)).replace('SHIFT','duplicate(delta.to_bits())' if bits==64 else 'columns(delta)').replace('ARMS',arms)+s[k:]
        s=s.replace('if t.is_zero() && l.is_zero() {','if a.len()>16 && t.is_zero() && l.is_zero() {')
    if 'a' in spec and spec != 'base': s=s.replace('let (mul, red) = (R::mul, R::reduce);','let red = R::reduce;')
    (root/path).write_text(s)
