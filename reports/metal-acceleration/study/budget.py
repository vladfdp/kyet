"""Separate command intervals and elapsed time on the same steady calls."""
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path("benches").resolve()))
from metal_summary import read_samples

median = statistics.median


def audit(root):
    """Report each process against its own fastest matched CPU median."""
    print("case\tslot\tcpu_us\twall_us\tgpu_us\toutside_us\tfirst5_us\tlast5_us\t"
          "command_over_budget\twall_under_budget\tspeedup\tinterval_ratio")
    for group in ("fresh", "prepared"):
        for batch in (64, 128):
            prefix = f"{group}/n20/b{batch}"
            for slot in range(1, 7):
                run = read_samples(root / f"steady-{slot}.tsv")[1]
                controls = ["cpu", "panels"] if group == "fresh" else ["panels"]
                cpu = min(median(w for i, (w, _) in run[f"{prefix}/{name}"].items() if i)
                          for name in controls)
                rows = [run[prefix + "/default"][i] for i in range(1, 16)]
                wall, gpu = zip(*rows)
                assert min(gpu) > 0
                times = [cpu, median(wall), median(gpu), median(w - g for w, g in rows),
                         median(wall[:5]), median(wall[-5:])]
                print(prefix, slot, *(f"{v/1000:.5f}" for v in times),
                      sum(10 * x > cpu for x in gpu), sum(10 * x < cpu for x in wall),
                      f"{cpu/median(wall):.6f}", f"{cpu/median(gpu):.6f}", sep="\t")


if __name__ == "__main__":
    audit(Path(sys.argv[1]))
