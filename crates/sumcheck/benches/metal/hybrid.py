#!/usr/bin/env python3
"""Build, check or record the CPU and first-fold Metal proofs from the workspace root."""

import argparse
import csv
import hashlib
import io
import json
import os
import platform
import re
import shlex
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

HERE = Path("crates/sumcheck/benches/metal")
BUILD = Path("target/sc31")
MANIFEST = BUILD / "build.json"
HOST = BUILD / "hybrid"
LIBRARY = BUILD / "libkyet_hybrid.dylib"
CRATES = ("kyet_field", "kyet_polynomial", "kyet_sumcheck")
COLUMNS = "shape variables order repetition position method iterations ns".split()
METHODS = ("cpu", "restart", "metal32", "metal64")


def require(ok, *message):
    """Stop before publishing a partial or inconsistent measurement."""
    if not ok:
        raise ValueError(" ".join(map(str, message)))


def output(*args):
    """Read the output of a version or source-control query."""
    return subprocess.check_output(args, text=True).strip()


def revision():
    """Require a clean checkout and return its complete commit ID."""
    require(not output("git", "status", "--porcelain"), "commit or isolate changes before recording")
    return output("git", "rev-parse", "HEAD")


def digest(path):
    """Hash the exact bytes of a build input or output."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sources():
    """Include the three libraries, workspace files, driver and Metal sources."""
    files = [Path("Cargo.toml"), Path("Cargo.lock")]
    files.extend(HERE / f for f in ("hybrid.py", "hybrid.rs", "hybrid.swift", "fold.metal"))
    for name in CRATES:
        folder = Path("crates") / name.removeprefix("kyet_")
        files.append(folder / "Cargo.toml")
        files.extend((folder / "src").rglob("*.rs"))
    return {str(p): digest(p) for p in sorted(files)}


def portable(value):
    """Represent local roots symbolically in the archived build record."""
    return str(value).replace(str(Path.cwd()), "$WORKSPACE").replace(str(Path.home()), "$HOME")


def settings():
    """Capture source, host and toolchain details before and after each operation."""
    flags = {k: portable(v) for k,v in os.environ.items()
             if k in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTUP_TOOLCHAIN", "RUSTC",
                      "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "MACOSX_DEPLOYMENT_TARGET",
                      "SDKROOT", "CARGO_BUILD_TARGET", "CARGO_BUILD_RUSTFLAGS"}
             or k.startswith("CARGO_PROFILE_RELEASE_")
             or (k.startswith("CARGO_TARGET_") and k.endswith("_RUSTFLAGS"))}
    return {
        "sources": sources(), "flags": flags, "platform": platform.platform(),
        "cpu": output("sysctl", "-n", "machdep.cpu.brand_string"),
        "ram": int(output("sysctl", "-n", "hw.memsize")), "logical_cpus": os.cpu_count(),
        "rustc": output("rustc", "-vV"), "cargo": output("cargo", "-V"),
        "swift": output("xcrun", "--sdk", "macosx", "swiftc", "--version"),
        "sdk": output("xcrun", "--sdk", "macosx", "--show-sdk-version"),
    }


def commands():
    """Build the release libraries, Swift dylib and a standalone Rust driver."""
    cargo = ["cargo", "build", "--release", "--locked", "--lib", "--message-format=json",
             "--target-dir", BUILD / "cargo"]
    for name in CRATES:
        cargo.extend(["-p", name.replace("_", "-")])
    swift = ["xcrun", "--sdk", "macosx", "swiftc", "-O", "-emit-library", "-module-name",
             "KyetHybrid", "-framework", "Metal", "-framework", "Foundation",
             "-module-cache-path", BUILD / "modules", "-Xlinker", "-install_name",
             "-Xlinker", "@rpath/" + LIBRARY.name, HERE / "hybrid.swift", "-o", LIBRARY]
    rust = ["rustc", "--edition=2024", "-C", "opt-level=3", "-L", "native=" + str(BUILD),
            "-l", "dylib=kyet_hybrid", "-C", "link-arg=-Wl,-rpath," + str(BUILD.resolve())]
    artifacts = {}
    for line in subprocess.check_output(cargo, text=True).splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message":
            print(event["message"].get("rendered") or event["message"]["message"], file=sys.stderr)
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        if name in CRATES:
            for file in event["filenames"]:
                if file.endswith(".rlib"):
                    require(name not in artifacts, "duplicate Cargo library", name)
                    artifacts[name] = Path(file).relative_to(Path.cwd())
    require(set(artifacts) == set(CRATES), "missing Cargo libraries", set(CRATES)-artifacts.keys())
    for directory in sorted({p.parent for p in artifacts.values()}):
        rust.extend(["-L", "dependency=" + str(directory), "-L", "dependency=" + str(directory/"deps")])
    for name in CRATES:
        rust.extend(["--extern", f"{name}={artifacts[name]}"])
    rust.extend([HERE / "hybrid.rs", "-o", HOST])
    subprocess.run(swift, check=True)
    subprocess.run(rust, check=True)
    return [[portable(arg) for arg in cmd] for cmd in (cargo, swift, rust)]


def binaries():
    """Identify both native outputs to reject stale or replaced executables."""
    return {p.name: digest(p) for p in (HOST, LIBRARY)}


def build():
    """Record a reproducible build only after all three compilers succeed."""
    BUILD.mkdir(parents=True, exist_ok=True)
    initial = settings()
    steps = commands()
    require(initial == settings(), "source or settings changed during compilation")
    manifest = dict(initial, commands=steps, executables=binaries())
    MANIFEST.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print("Built", HOST, "and", LIBRARY)


def checked_build():
    """Validate the saved build against the current sources, environment and files."""
    require(MANIFEST.is_file(), "use --build first")
    saved = json.loads(MANIFEST.read_bytes())
    require(saved == dict(settings(), commands=saved["commands"], executables=binaries()),
            "build, sources or settings changed, use --build again")
    return saved


def device_info(stderr):
    """Read the Swift metadata stream without mixing it with the TSV."""
    fields = {}
    for line in stderr.splitlines():
        if not line.startswith("KYET_METAL_"):
            print(line, file=sys.stderr)
            continue
        key, value = line.removeprefix("KYET_METAL_").split("\t", 1)
        key = key.lower()
        require(key not in fields and value, "invalid Metal field", key)
        fields[key] = value if key == "device" else int(value)
    times = ("setup_ns", "pipeline32_ns", "pipeline64_ns")
    require(fields.keys() == {"device", "has64", *times} and fields["has64"] == 1
            and min(fields[k] for k in times) > 0, "missing Metal device or pipeline")
    fields["has64"] = True
    return fields


def validate(raw):
    """Require all 640 blocks in order and stable per-method iteration counts."""
    rows = csv.reader(io.StringIO(raw.decode()), delimiter="\t")
    require(next(rows, None) == COLUMNS, "unexpected measurements header")
    for shape in ("product", "cubic"):
        for n in (8,12,16,18):
            counts = {}
            for repeat in range(1,11):
                orders = ("forward", "reverse") if repeat % 2 else ("reverse", "forward")
                for order in orders:
                    methods = METHODS if order == "forward" else METHODS[::-1]
                    for pos,method in enumerate(methods, 1):
                        key = [shape,str(n),order,str(repeat),str(pos),method]
                        row = next(rows, [])
                        require(len(row) == len(COLUMNS) and row[:6] == key,
                                "missing or out-of-order block", key)
                        count, ns = map(int,row[6:])
                        require(count > 0 and count.bit_count() == 1 and ns > 0
                                and counts.setdefault(method,count) == count,
                                "invalid count or duration", key)
    require(next(rows, None) is None, "unexpected trailing data")


def invoke(check):
    """Use one process for device setup, validation and the optional measurement."""
    cmd = [HOST, HERE / "fold.metal"]
    if check:
        cmd.append("--check")
    child = subprocess.run(cmd, capture_output=True)
    if not check:
        # Preserve partial blocks even if validation or post-run checks fail.
        attempts = Path("target/bench-runs")
        attempts.mkdir(parents=True, exist_ok=True)
        attempt = Path(tempfile.mkdtemp(prefix="hybrid-attempt-", dir=attempts))
        (attempt / "stdout.tsv").write_bytes(child.stdout)
        (attempt / "stderr.txt").write_bytes(child.stderr)
        print("Saved device attempt", attempt, file=sys.stderr)
    stderr = child.stderr.decode(errors="replace")
    if child.returncode:
        print(stderr, file=sys.stderr)
        child.check_returncode()
    info = device_info(stderr)
    if check:
        require(child.stdout == b"ok\t8\t32\n", "incomplete eight-fixture validation")
    else:
        validate(child.stdout)
    return info, child.stdout


def utc():
    """Return a timestamp for this invocation."""
    return datetime.now(timezone.utc).isoformat()


def record(name):
    """Stage both files together and publish only a complete clean-revision capture."""
    require(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]*",name), "invalid run name")
    destination = Path("target/bench-runs") / name
    require(not destination.exists() and not destination.is_symlink(), "run exists", name)
    rev = revision()
    manifest = checked_build()
    started = utc()
    info, raw = invoke(False)
    finished = utc()
    require(revision() == rev and checked_build() == manifest, "revision or build changed during run")
    metadata = dict(
        name=name, format="kyet-hybrid-v1", complete=True,
        source={"revision":rev, "status":"", "sumcheck":"hybrid"},
        command=shlex.join(["python3","-B",str(HERE/"hybrid.py"),"--run",name]),
        settings=manifest, started_utc=started, finished_utc=finished,
        raw_sha256=hashlib.sha256(raw).hexdigest(), **info)
    contents = json.dumps(metadata, indent=2, sort_keys=True) + "\n"
    require(not any(s in contents for s in ("/Users/", "/home/", "/tmp/", "/private/")),
            "local path in build record")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        stage = Path(temp)/"record"
        stage.mkdir()
        (stage/"raw.tsv").write_bytes(raw)
        (stage/"metadata.json").write_text(contents)
        stage.rename(destination)
    print("Recorded", destination, "with 640 paired blocks on", info["device"])


def main():
    """Dispatch a native build, correctness check or full measurement."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--build", action="store_true")
    action.add_argument("--check", action="store_true")
    action.add_argument("--run", metavar="NAME")
    args = parser.parse_args()
    try:
        require(sys.platform == "darwin" and (HERE/"hybrid.swift").is_file(),
                "run from the workspace root on macOS with Rust and Xcode command line tools")
        if args.build:
            build()
        elif args.check:
            checked_build()
            info, _ = invoke(True)
            print("Checked 8 fixtures and 32 proofs on", info["device"])
        else:
            record(args.run)
    except (OSError, KeyError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
