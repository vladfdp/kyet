"""Audit the eight balanced four-point runs, then compare per-process medians."""
from pathlib import Path
import sys

from balanced import compare, verify

ARMS = "cpu workers4 copy-each copy-once separate resident cpu-prepared resident-prepared".split()
PEAKS = [16819552, 16918144, 35693824, 42083584, 35792128, 42083584, 16917856, 42083584]
PREFIX = "resident/n20/b128/p4/"
REVISION = "8fa4901889c65f5edbdb14b421d49c9556c7d51d"
SQUARE = [0, 1, 7, 2, 6, 3, 5, 4]
PAIRS = [("cpu", ARMS[1:6]), ("workers4", ARMS[2:6]),
         ("cpu-prepared", ["resident-prepared"]),
         ("copy-each", ["copy-once", "separate"]),
         ("copy-once", ["resident"]), ("separate", ["resident"]),
         ("resident", ["resident-prepared"])]


if __name__ == "__main__":
    assert len(sys.argv) == 2 or sys.argv[2:] == ["--isolated"]
    runs = verify(Path(sys.argv[1]), REVISION, PREFIX, ARMS, SQUARE, PEAKS,
                  isolated=len(sys.argv) == 3)
    compare(runs, PREFIX, ARMS, PAIRS)
