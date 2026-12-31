"""Generate leaf layout and tile variants starting at a71ba3c."""
from pathlib import Path
import shutil
import sys
base=Path(sys.argv[1])
for name in ['base','f','fz','fza','fzas','za']:
    root=base/name
    for part in ['field','poly']:
        shutil.copytree(base/'source'/part,root/part,dirs_exist_ok=True)
    pm=root/'field/arithmetic/radix4/pmull.rs'
    s=pm.read_text()
    if name!='base':
        a=s.index('            let x = core::array::from_fn(|i| pack(v[i].to_bits()')
        b=s.index('\n        }\n        return;',a)
        s=s[:a]+'''            let [a,b,c,d]=v.as_chunks::<2>().0.try_into().map(|q:[[F;2];4]|q.map(|[x,y]|pack(x.to_bits(),y.to_bits()))).unwrap();
            // SAFETY: NEON lane interleaving is enabled by the module gate.
            let (low,high)=(|x,y|unsafe{vzip1q_u64(x,y)},|x,y|unsafe{vzip2q_u64(x,y)});
            let cols=[low(a,c),high(a,c),low(b,d),high(b,d)];
            let [w,x,y,z]=quad::<INV,Pair64>(cols,[t,l,xor(l,shift)]);
            v.as_chunks_mut::<2>().0.copy_from_slice(&[low(w,x),low(y,z),high(w,x),high(y,z)].map(unpack));'''+s[b:]
        s=s.replace('let top = high(t, duplicate(0x87));','let top = high(t, duplicate(0x86));').replace('vextq_u64::<1>(duplicate(0), t)','vextq_u64::<1>(t, t)')
        k=s.index('    blocks(data, maps, h,',s.index('pub(super) fn packed128'))
        s=s[:k]+'''    if h==1 {
        for (x,&[t,l]) in data.as_chunks_mut::<4>().0.iter_mut().zip(maps){
            let t=columns(t+p); let l=columns(l+q);
            let f=[t,l,[xor(l[0],shift[0]),xor(l[1],shift[1])]];
            *x=quad::<INV,Single128>(x.map(words),f).map(element);
        }
        return
    }
'''+s[k:]
    pm.write_text(s)
    plan=root/'poly/additive/binary.rs'
    s=plan.read_text()
    tile,grain,minsplit={'base':(12,512,8),'f':(12,512,8),'fz':(10,1024,8),'fza':(12,1024,9),'fzas':(14,1024,10),'za':(12,256,7)}[name]
    s=s.replace('12usize.saturating',f'{tile}usize.saturating').replace('GRAIN: usize = 512',f'GRAIN: usize = {grain}').replace('.max(8).min(bits)',f'.max({minsplit}).min(bits)')
    plan.write_text(s)
