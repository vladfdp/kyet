"""Audit the 22 orders and compare paired process medians on the same packed fixture."""
from pathlib import Path
import sys

from balanced import compare, verify

ARMS = "panels cpu default v7 v8 v9 v10 v11 v12 fresh-panels fresh-default".split()
PREFIX = "blocked/n20/b128/"
REVISION = "bb37ec594dd14e1195da566ddbf01ca3b3e99947"
SQUARE = [0, 1, 10, 2, 9, 3, 8, 4, 7, 5, 6]
PEAKS = [16_812_448, 16_812_352, 35_686_720, *([35_703_104] * 4),
         35_686_720, 35_686_720, 16_812_448, 35_686_720]
PAIRS = [("cpu", ["panels", "default"]), ("faster", ARMS[2:9]),
         ("default", ARMS[3:9]), ("v7", ARMS[4:7]),
         ("fresh-panels", ["fresh-default"])]


if __name__ == "__main__":
    runs = verify(Path(sys.argv[1]), REVISION, PREFIX, ARMS, SQUARE, PEAKS)
    compare(runs, PREFIX, ARMS, PAIRS)
