"""Report sensitivity to the fastest CPU and slowest GPU at fixed timing boundaries."""
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path("benches").resolve()))
from metal_summary import read_samples


def check(root):
    """Use every measured call, including slow ones, and preserve each campaign."""
    prefix = "resident/n20/b128/p4/"
    print("campaign\tmethod\tfastest_cpu_us\tslowest_wall_us\tmin_gpu_us\tmax_gpu_us\t"
          "min_cpu_max_wall_ratio\tabove_10_vs_local_cpu_median\tcount")
    for series in ("resident", "isolated"):
        runs = [read_samples(root / f"{series}-{i}.tsv")[1] for i in range(1, 9)]
        for method in ("copy-each", "copy-once", "separate", "resident", "resident-prepared"):
            control = "cpu-prepared" if method == "resident-prepared" else "cpu"
            cpu, wall, gpu = [], [], []
            wins = 0
            for run in runs:
                local = [w for i, (w, _) in run[prefix + control].items() if i]
                cpu.extend(local)
                for i, (w, g) in run[prefix + method].items():
                    if i:
                        wall.append(w)
                        gpu.append(g)
                        wins += 10 * w < statistics.median(local)
            assert len(cpu) == len(wall) == len(gpu) == 120
            print(series, method, min(cpu)/1000, max(wall)/1000, min(gpu)/1000, max(gpu)/1000,
                  f"{min(cpu)/max(wall):.5f}", wins, len(wall), sep="\t")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
