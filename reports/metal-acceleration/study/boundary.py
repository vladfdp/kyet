"""Report medians of local pairs, keeping input lifetimes and CPU worker counts distinct."""
from pathlib import Path
import statistics
import sys
sys.path.insert(0, str(Path("benches").resolve()))
from metal_summary import read_samples

median = statistics.median


def tests(mode):
    """Choose controls by the data format and preparation boundary."""
    if mode == "interleave":
        for a,b in [("trial-drop","default-drop"), ("trial-release","tables"),
                    ("trial-drop","tables"), ("trial-resident","default-resident"),
                    ("cpu","tables")]:
            yield "interleave",a,b
    else:
        for batch in [64,128]:
            for group in ["fresh","prepared"]:
                names = ["cpu","panels","faster","workers4"] if group=="fresh" else ["panels"]
                for a in names:
                    yield f"{group}/n20/b{batch}",a,"default"


def compare(root, mode, count):
    """Compute each process estimate first to keep its calls together."""
    runs=[read_samples(root / f"{mode}-{i}.tsv")[1] for i in range(1,count+1)]
    blocks = 14 if mode=="interleave" else 1
    print("case\tcontrol\tnew\tcontrol_us\tnew_us\tmin_ratio\tmedian_ratio\tmax_ratio\twins\tabove_10\tblockwins\t" +
          "\t".join(f"ratio{i+1}" for i in range(count)))
    for group, base, candidate in tests(mode):
        aa,bb,ratios=[],[],[]
        blockwins=0
        for run in runs:
            a,b=[],[]
            for block in range(blocks):
                prefix = f"{group}/b{block:02}/" if blocks>1 else group+"/"

                def time(name):
                    return median(row[0] for i,row in run[prefix+name].items() if i)/1e3
                a.append(min(time("cpu"),time("panels")) if base=="faster" else time(base))
                b.append(time(candidate))
            blockwins += sum(x>y for x,y in zip(a,b))
            aa.append(median(a))
            bb.append(median(b))
            ratios.append(median(x/y for x,y in zip(a,b)))
        row=[group,base,candidate,median(aa),median(bb),min(ratios),median(ratios),
             max(ratios),sum(x>1 for x in ratios),sum(x>10 for x in ratios),blockwins,*ratios]
        print("\t".join(f"{x:.5f}" if isinstance(x,float) else str(x) for x in row))


if __name__=="__main__":
    compare(Path(sys.argv[1]),sys.argv[2],int(sys.argv[3]))
