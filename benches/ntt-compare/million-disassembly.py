#!/usr/bin/env python3
"""Inspect Apple AArch64 short Binary64 loops in the published parallel binaries."""

import argparse
import csv
import hashlib
from pathlib import Path
import re
import subprocess
import sys

# Rust v0 symbol names encode const usize values in hex and const bool in binary.
SHORT = re.compile(r"6blocks5shortKj(4|10)_.*8Binary64.*8packed64Kb([01])_")
OPCODE = re.compile(r"^\s*([0-9a-f]+):\s+[0-9a-f]{8}\s+(\S+)")


def inspect(executable, disassembler):
    """Read static instruction counts between adjacent text symbols."""
    symbols = subprocess.check_output(["nm", "-n", executable], text=True).splitlines()
    text = [(int(line.split()[0], 16), line.split()[2]) for line in symbols
            if re.match(r"^[0-9a-f]+ [tT] ", line)]
    results = {}
    for (start, name), (stop, _) in zip(text, text[1:]):
        found = SHORT.search(name)
        if found is None:
            continue
        quarter = int(found[1], 16)
        direction = ("forward", "inverse")[int(found[2])]
        cmd = [disassembler, "-d", f"--start-address={start:#x}",
               f"--stop-address={stop:#x}", executable]
        body = subprocess.check_output(cmd, text=True)
        ops = [(m[1], m[2], line) for line in body.splitlines() if (m := OPCODE.match(line))]
        if not ops or 4 * len(ops) != stop - start:
            raise ValueError(f"unrecognized disassembly for {name}")
        pmull = sum(op.startswith("pmull") for _, op, _ in ops)
        calls = [(addr, line) for addr, op, line in ops if op in ("bl", "blr")]
        targets = [addr for addr, line in calls if "8packed64Kb" in line]
        key = quarter, direction
        if key in results:
            raise ValueError(f"duplicate loop {key}")
        results[key] = [hex(start), len(ops), pmull, len(calls),
                        ",".join("0x" + addr for addr in targets) or "-"]
    if len(results) != 4:
        raise ValueError(f"expected four short loops in {executable}")
    return results


def main():
    """Verify recorded hashes and report loop counts in tab-separated form."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("release", type=Path)
    parser.add_argument("builds", type=Path)
    args = parser.parse_args()
    tool = subprocess.check_output(["xcrun", "--find", "llvm-objdump"], text=True).strip()
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(["profile", "quarter", "direction", "start", "instructions", "pmull",
                  "calls", "packed64_call_sites"])
    with args.builds.open() as src:
        for record in csv.DictReader(src, delimiter="\t"):
            profile = record["profile"]
            executable = args.release / f"million-parallel-{profile}"
            if hashlib.sha256(executable.read_bytes()).hexdigest() != record["sha256"]:
                raise ValueError(f"binary does not match the recorded run: {executable}")
            for key, counts in sorted(inspect(executable, tool).items()):
                out.writerow([profile, *key, *counts])


if __name__ == "__main__":
    main()
