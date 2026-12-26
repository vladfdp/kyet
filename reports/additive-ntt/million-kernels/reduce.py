"""Verify matching full-transform observations before computing per-change medians."""
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys

def reduce(root):
    """Match trial numbers and check mirrored order and all six kernel variants."""
    groups=defaultdict(lambda:defaultdict(dict))
    for p in sorted(root.glob('run-*.tsv')):
        with p.open() as stream:
            for r in csv.DictReader(stream,delimiter='\t'):
                k=tuple(int(r[c]) for c in ['bits','inverse','workers'])
                t=int(r['reverse']),int(r['round'])
                name=r['mode']
                trial=groups[k][t]
                if name in trial or int(r['ns'])<=0:
                    raise ValueError(f'bad entry {k} {t} {name}')
                trial[name]=(int(r['ns']),int(r['position']))
    with (root/'speed.tsv').open('w') as stream:
        out=csv.writer(stream,delimiter='\t',lineterminator='\n')
        out.writerow('bits inverse workers mode samples median_ns a_ns b_ns ratio q1 q3'.split())
        for k,runs in sorted(groups.items()):
            trials=sorted(runs)
            n=len(trials)//2
            labels=['base','f','fz','fza','fzas','za']
            if trials!=[(s,i+1) for s in (0,1) for i in range(n)]:
                raise ValueError(f'missing rounds {k}')
            if not all(set(row)==set(labels) and sorted(v for _,v in row.values())==list(range(6)) for row in runs.values()):
                raise ValueError(f'incomplete order {k}')
            ratios=[]
            for name in labels:
                if any(runs[s,i][name][1]+runs[1-s,i][name][1]!=5 for s,i in trials):
                    raise ValueError(f'order error {k}')
                ns=[runs[t][name][0] for t in trials]
                ratios_t=sorted(runs[t]['base'][0]/v for t,v in zip(trials,ns))
                ratios.append(f'{name}={median(ns)*1e-6:.3f}ms/{median(ratios_t):.3f}x')
                out.writerow([*k,name,len(ns),median(ns),median(ns[:n]),median(ns[n:]),*[round(median(v),6) for v in (ratios_t,ratios_t[:n],ratios_t[n:])]])
            print(*k,*ratios)

if __name__=="__main__":
    reduce(Path(sys.argv[1]))
