"""Preserve the eight allocation experiments and compare adjacent processes."""
import csv
import json
from pathlib import Path
from statistics import median as med
import sys


def load(path):
    """Load raw TSV files from the cost campaign or read a compact export."""
    if path.is_file():
        return json.loads(path.read_text())
    out = {}
    for trial in sorted(path.glob('*.tsv')):
        with trial.open() as f:
            rows = csv.reader(f, delimiter="\t")
            columns = next(rows)
            out[trial.stem] = [[int(b), arm, *map(int, x)] for b, arm, *x in rows]
    return {"columns": columns, "runs":out}


def summary(data):
    """Use medians of 15 warm calls per block, then medians across the 16 rotations."""
    assert len(data["runs"]) == 16
    arms = ["cpu","drop","zero-drop","release","zero-release","owned","resident","one-pair"]
    stats = {}
    for label, rows in data["runs"].items():
        assert len(rows) == 16 * len(arms) * 20
        assert {(r[0],r[1],r[2]) for r in rows} == {(i,a,j) for i in range(16) for a in arms for j in range(20)}
        stats[label] = {}
        for arm in arms:
            blocks = []
            for block in range(16):
                warm = [r for r in rows if r[0]==block and r[1]==arm and r[2]>=5]
                blocks.append([med(r[i] for r in warm) for i in range(3,8)])
            stats[label][arm]=blocks
            yield [label,arm,*[med(vals) for vals in zip(*blocks)]]
    for arm in arms:
        def center(i,rev):
            return med(r[0] for r in stats[f"{i}-{rev}"][arm])
        ab = [center(i,'b')/center(i,'a') for i in range(1,9)]
        print(arm, 'A,B µs', *(round(med(center(i,rev) for i in range(1,9))/1e3,3) for rev in 'ab'),
              'B/A-1%',round(100*(med(ab)-1),2),'range',round(100*(min(ab)-1),2),round(100*(max(ab)-1),2),
              'B pack,eval,device µs',*(round(med(med(r[j] for r in stats[f"{i}-b"][arm]) for i in range(1,9))/1e3,3) for j in (1,2,3)),file=sys.stderr)
    for k in ['a','b']:
        for old,new in [('drop','release'),('zero-drop','drop'),('zero-release','release'),('drop','owned')]:
            ratios=[med(y[0]/x[0] for x,y in zip(stats[f"{i}-{k}"][old],stats[f"{i}-{k}"][new])) for i in range(1,9)]
            print(k,old,new,'change %', round((med(ratios)-1)*100,2), 'wins',sum(r<1 for r in ratios),file=sys.stderr)


if __name__ == "__main__":
    data = load(Path(sys.argv[1]))
    if len(sys.argv)>2:
        Path(sys.argv[2]).write_text(json.dumps(data,separators=(',',':'))+"\n")
    print("run\tarm\twall_ns\tpack_ns\teval_ns\tgpu_ns\tpool_bytes")
    for row in summary(data):
        print("\t".join(map(str,row)))
