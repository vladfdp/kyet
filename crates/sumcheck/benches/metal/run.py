#!/usr/bin/env python3
"""Build, validate or record paired first-fold samples on macOS, from the workspace root."""

import argparse
import csv
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent.relative_to(Path.cwd().resolve())
BUILD = Path("target/sc16")
CPU = BUILD / "fold-cpu"
GPU = BUILD / "fold-metal"
MANIFEST = BUILD / "build.json"
CASES = [(n, k) for k in (2, 10) for n in (8, 12, 16, 18)]
HEADER = ("variables", "columns", "mode", "sample", "elapsed_ns", "alloc_ns",
          "pack_ns", "submit_ns", "wait_ns", "readback_ns", "gpu_ns")


def output(*args):
    """Run a local tool, keeping trailing TSV fields intact."""
    return subprocess.check_output(list(map(str, args)), text=True).rstrip("\n")


def digest(path):
    """Hash a source file, executable or generated fixture."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sources():
    """Fingerprint the host tools, kernel, manifests and Rust libraries."""
    files = [Path("Cargo.toml"), Path("Cargo.lock"), *HERE.glob("fold.*"), HERE / "run.py"]
    for name in ("field", "polynomial", "sumcheck"):
        folder = Path("crates") / name
        files.append(folder / "Cargo.toml")
        files.extend((folder / "src").rglob("*.rs"))
    return {str(p.relative_to(HERE) if p.is_relative_to(HERE) else p): digest(p)
            for p in sorted(files)}


def build():
    """Compile the two standalone programs without adding a workspace package."""
    BUILD.mkdir(parents=True, exist_ok=True)
    cargo = ["cargo", "build", "--locked", "--release", "--lib", "--message-format=json",
             "-p", "kyet-field", "-p", "kyet-polynomial", "--target-dir", BUILD / "cargo"]
    rust = ["rustc", "--edition=2024", "-C", "opt-level=3"]
    expected = {"kyet_field", "kyet_polynomial"}
    artifacts = {}
    for line in subprocess.check_output(cargo, text=True).splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message":
            print(event["message"]["rendered"])
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        for file in event["filenames"]:
            if name in expected and file.endswith(".rlib"):
                if name in artifacts:
                    raise ValueError(f"duplicate artifact for {name}")
                artifacts[name] = Path(file).relative_to(Path.cwd())
    if artifacts.keys() != expected:
        raise ValueError(f"missing artifacts for {expected - artifacts.keys()}")
    for directory in sorted({p.parent for p in artifacts.values()}):
        rust.extend(["-L", f"dependency={directory}", "-L", f"dependency={directory}/deps"])
    for name in sorted(artifacts):
        rust.extend(["--extern", f"{name}={artifacts[name]}"])
    rust.extend([HERE / "fold.rs", "-o", CPU])
    commands = [
        cargo, rust,
        ["xcrun", "swiftc", "-O", "-framework", "Metal", "-module-cache-path",
         BUILD / "modules", HERE / "fold.swift", "-o", GPU],
    ]
    for command in commands[1:]:
        subprocess.run(command, check=True)
    settings = {
        "sources": sources(), "executables": {p.name: digest(p) for p in (CPU, GPU)},
        "commands": [[str(arg) for arg in cmd] for cmd in commands],
        "cargo": output("cargo", "-V"), "rustc": output("rustc", "-vV"),
        "swift": output("xcrun", "swiftc", "--version"),
        "sdk": output("xcrun", "--show-sdk-version"),
        "flags": {k: v for k, v in os.environ.items()
                  if k in ("CARGO_BUILD_TARGET", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "MACOSX_DEPLOYMENT_TARGET")
                  or k.startswith("CARGO_PROFILE_RELEASE_")},
    }
    MANIFEST.write_text(json.dumps(settings, indent=2, sort_keys=True) + "\n")


def case(folder, n, k, samples, warmup, reverse):
    """Check all output counts and timings from a pair of executable invocations."""
    fixture = folder / "fixture.bin"
    output(CPU, fixture, n, k, 0, 0)
    count = k << (n - 1)
    if fixture.stat().st_size != 16 + 32 * count:
        raise ValueError("unexpected fixture length")
    settings = {"fixture_sha256": digest(fixture)}
    commands = [[GPU, fixture, HERE / "fold.metal", samples, warmup,
                 "reverse" if reverse else "forward"]]
    if samples:
        commands.insert(0, [CPU, fixture, n, k, samples, warmup])
    rows = []
    for command in reversed(commands) if reverse else commands:
        for line in output(*command).splitlines():
            if line.startswith("#"):
                key, value = line[1:].split("\t", 1)
                settings[key] = value
                continue
            row = [n, k, *line.split("\t")]
            if len(row) != len(HEADER) or int(row[4]) <= 0:
                raise ValueError(f"invalid sample {row}")
            if row[2].endswith("_full") and sum(map(int, row[5:10])) != int(row[4]):
                raise ValueError("component timestamps disagree with elapsed time")
            rows.append(row)
    if not samples and int(settings["host_verified"]) != count:
        raise ValueError("incomplete host check")
    modes = ["cpu"]
    if "unavailable" not in settings:
        for width in ("u32", "u64"):
            for suffix in ("full", "resident"):
                mode = width + "_" + suffix
                if int(settings["verified_" + mode]) != count:
                    raise ValueError(f"incomplete {mode} validation")
                modes.append(mode)
    print(f"n={n} k={k} outputs={count}", settings.get("device", settings.get("unavailable")))
    if samples:
        if len(rows) != len(modes) * samples:
            raise ValueError("unexpected sample count")
        for mode in modes:
            selected = [r for r in rows if r[2] == mode]
            if [int(r[3]) for r in selected] != list(range(samples)):
                raise ValueError(f"missing or duplicate samples in {mode}")
            print(f"  {mode} median {statistics.median(int(r[4]) for r in selected)} ns")
    return settings, rows


def main():
    """Validate all cases or publish a complete immutable measurement run."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--build", action="store_true")
    action.add_argument("--check", action="store_true")
    action.add_argument("--run")
    parser.add_argument("--reverse", action="store_true")
    parser.add_argument("--samples", type=int, default=10)
    parser.add_argument("--warmup", type=int, default=3)
    args = parser.parse_args()
    if args.build:
        build()
        return
    if not MANIFEST.exists():
        parser.error("build the benchmark using --build first")
    settings = json.loads(MANIFEST.read_text())
    if settings["sources"] != sources() or any(
            settings["executables"][p.name] != digest(p) for p in (CPU, GPU)):
        parser.error("the source or executables changed, rerun --build")
    if args.check:
        with tempfile.TemporaryDirectory(dir=BUILD) as folder:
            for n, k in [(2, 2), *CASES]:
                case(Path(folder), n, k, 0, 1, False)
        return
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", args.run):
        parser.error("invalid run name")
    if args.samples < 10 or args.warmup < 1:
        parser.error("use at least ten samples and one warmup")
    dest = Path("target/bench-runs") / args.run
    if dest.exists() or dest.is_symlink():
        parser.error("run already exists")
    dest.parent.mkdir(parents=True, exist_ok=True)
    run = {
        "name": args.run, "revision": output("git", "rev-parse", "HEAD"),
        "status": output("git", "status", "--short"), "platform": platform.platform(),
        "cpu": output("sysctl", "-n", "machdep.cpu.brand_string"),
        "ram": int(output("sysctl", "-n", "hw.memsize")),
        "seed": "0xffc7451a8e63019b", "settings": settings, "options": vars(args), "cases": {},
    }
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        folder = Path(temp)
        staged = folder / "run"
        staged.mkdir()
        with (staged / "samples.tsv").open("w", newline="") as stream:
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            writer.writerow(HEADER)
            for n, k in reversed(CASES) if args.reverse else CASES:
                metadata, rows = case(folder, n, k, args.samples, args.warmup, args.reverse)
                run["cases"][f"{n}/{k}"] = metadata
                writer.writerows(rows)
        run["samples_sha256"] = digest(staged / "samples.tsv")
        (staged / "run.json").write_text(json.dumps(run, indent=2, sort_keys=True) + "\n")
        staged.rename(dest)
    print("Recorded", dest)


if __name__ == "__main__":
    main()
