#!/usr/bin/env python3
"""Measure serial peak allocation requests on the storage matrix, twice."""
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from review import clean, digest, run_path


def main():
    """Compile against this checkout and require identical repeated measurements."""
    rev = clean()
    folder = run_path(Path("target/bench-runs"), sys.argv[1])
    source = Path(__file__).with_name("heap_review.rs")
    command = ["cargo", "build", "--release", "--lib", "--locked", "--features",
               "parallel", "-p", "kyet-sumcheck", "--message-format=json"]
    flags = ["rustc", "--edition=2024", "-Copt-level=3"]
    crates = {}
    for d in map(json.loads, sp.check_output(command, text=True).splitlines()):
        if d["reason"] == "compiler-artifact" and d["target"]["name"].startswith("kyet_"):
            library, = [name for name in d["filenames"] if name.endswith(".rlib")]
            crates[d["target"]["name"]] = Path(library)
    if set(crates) != {"kyet_field", "kyet_polynomial", "kyet_sumcheck"}:
        raise ValueError("unexpected set of libraries")
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        binary = Path(tmp) / "heap"
        args = flags.copy()
        for name, path in crates.items():
            args.extend(["--extern", f"{name}={path}", "-L", f"dependency={path.parent}/deps"])
        sp.run([*args, source, "-o", binary], check=True)
        a = sp.check_output([binary])
        b = sp.check_output([binary])
    if a != b or len(a.splitlines()) != 97 or rev != clean():
        raise ValueError("repeat, source or coverage mismatch")
    folder.mkdir(parents=True)
    (folder / "heap.tsv").write_bytes(a)
    data = dict(revision=rev, sha256=digest(folder / "heap.tsv"), command=command,
                flags=flags, rustc=sp.check_output(["rustc", "-vV"], text=True), repeats=2)
    (folder / "heap.json").write_text(json.dumps(data, indent=2) + "\n")
    print(rev, data)


if __name__ == "__main__":
    main()
