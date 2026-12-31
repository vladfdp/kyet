#!/usr/bin/env python3
"""Record a named kyet benchmark run in an isolated directory."""

import argparse
import hashlib
import json
import os
import platform
import re
import subprocess
import tempfile
from pathlib import Path

from run_data import DEFAULT_ROOT, SCHEMA_VERSION, check_case_set, iteration_times, run_path

WORKSPACE = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cargo_configs():
    """Collect config digests in lookup order without copying local config contents."""
    cargo_home = (WORKSPACE / os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    directories = [WORKSPACE / ".cargo", *(p / ".cargo" for p in WORKSPACE.parents), cargo_home]
    configs = []
    for directory in dict.fromkeys(directories):
        for name in ("config", "config.toml"):
            path = directory / name
            if path.is_file():
                configs.append(digest(path))
                break
    return configs


def build_environment():
    """Capture build settings while allowing output directories to vary across runs."""
    exact = {
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_INCREMENTAL",
        "RUSTC",
        "RUSTC_BOOTSTRAP",
        "RUSTC_WORKSPACE_WRAPPER",
        "RUSTC_WRAPPER",
        "RUSTFLAGS",
        "RUST_TARGET_PATH",
        "RUSTUP_TOOLCHAIN",
    }
    output_paths = {"CARGO_BUILD_BUILD_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_TARGET_DIR"}
    return {
        key: value
        for key, value in os.environ.items()
        if key not in output_paths
        and (key in exact or key.startswith(("CARGO_BUILD_", "CARGO_PROFILE_", "CARGO_TARGET_")))
    }


def command_output(*args):
    return subprocess.check_output(args, cwd=WORKSPACE, text=True).strip()


def run_settings(features, measurement):
    """Collect the settings that must match when comparing two revisions."""
    # Hash benchmark definitions separately from the library code being compared.
    definitions = sorted(
        [*WORKSPACE.glob("benches/common/**/*.rs"), *WORKSPACE.glob("crates/*/benches/**/*.rs")]
    )
    manifests = [WORKSPACE / "Cargo.toml", *sorted(WORKSPACE.glob("crates/*/Cargo.toml"))]
    rustc = os.environ.get("RUSTC") or os.environ.get("CARGO_BUILD_RUSTC") or "rustc"
    target_cpus = command_output(rustc, "--print", "target-cpus").splitlines()
    native_cpu = next(
        (line.strip() for line in target_cpus if line.lstrip().startswith("native ")),
        None,
    )
    return {
        "benchmark sources": {p.relative_to(WORKSPACE).as_posix(): digest(p) for p in definitions},
        "Cargo manifests": {p.relative_to(WORKSPACE).as_posix(): digest(p) for p in manifests},
        "Cargo.lock": digest(WORKSPACE / "Cargo.lock"),
        "Cargo config": cargo_configs(),
        "Cargo features": features,
        "build environment": build_environment(),
        "cargo": command_output("cargo", "-V"),
        "rustc": command_output(rustc, "-vV"),
        "platform": {
            "os": platform.platform(),
            "processor": platform.processor(),
            "native_cpu": native_cpu,
            "logical_cpus": os.cpu_count(),
        },
        "measurement options": measurement,
    }


def read_samples(directory):
    """Pair each fresh Criterion sample with its throughput by full benchmark ID."""
    samples = {}
    for path in directory.rglob("new/sample.json"):
        metadata = json.loads(path.with_name("benchmark.json").read_text())
        benchmark_id = metadata["full_id"]
        if benchmark_id in samples:
            raise ValueError(f"duplicate benchmark ID: {benchmark_id}")
        sample = json.loads(path.read_text())
        try:
            iteration_times(sample)
        except ValueError as error:
            raise ValueError(f"{benchmark_id}: {error}") from error
        samples[benchmark_id] = {**sample, "throughput": metadata["throughput"]}
    return samples


def record(args):
    """Publish a named run only after verifying that every selected case was measured."""
    root = args.root.resolve()
    destination = run_path(root, args.run)
    if destination.exists() or destination.is_symlink():
        raise ValueError(f"run already exists: {destination}")
    root.mkdir(parents=True, exist_ok=True)

    features = sorted(set(re.split(r"[\s,]+", args.features.strip())) - {""})
    measurement = {
        "warm-up-time": args.warm_up_time,
        "measurement-time": args.measurement_time,
        "sample-size": args.sample_size,
        "nresamples": args.nresamples,
    }
    settings = run_settings(features, measurement)
    source = {
        "revision": command_output("git", "rev-parse", "HEAD"),
        "status": command_output("git", "status", "--short"),
    }
    targets = list(dict.fromkeys(args.bench or ["field", "polynomial"]))
    if "metal" in targets and (
        platform.system() != "Darwin" or platform.machine() not in ("arm64", "aarch64")
    ):
        raise ValueError("the metal benchmark requires native Apple Silicon macOS")
    cargo = ["cargo", "bench", "--locked", "--workspace"]
    for target in targets:
        cargo.extend(["--bench", target])
    if features:
        cargo.extend(["--features", ",".join(features)])
    bench_filter = [] if args.filter is None else [args.filter]
    timing_flags = [
        value
        for option, setting in measurement.items()
        if setting is not None
        for value in (f"--{option}", str(setting))
    ]

    # Stage beside the destination so one rename publishes the samples and manifest together.
    with tempfile.TemporaryDirectory(prefix=".recording-", dir=root) as temporary:
        staged = Path(temporary) / "run"
        criterion = staged / "criterion"
        criterion.mkdir(parents=True)
        env = {**os.environ, "CRITERION_HOME": str(criterion)}
        listing = subprocess.check_output(
            [*cargo, "--", "--list", "--format", "terse", *bench_filter],
            cwd=WORKSPACE,
            env=env,
            text=True,
        )
        suffix = ": benchmark"
        listed = [line.removesuffix(suffix) for line in listing.splitlines() if line.endswith(suffix)]
        if not listed:
            raise ValueError(f"no benchmark cases matched {args.filter!r}")
        if len(listed) != len(set(listed)):
            raise ValueError("duplicate benchmark IDs in Criterion's case list")

        subprocess.run(
            [*cargo, "--", *timing_flags, *bench_filter],
            cwd=WORKSPACE,
            env=env,
            check=True,
        )
        samples = read_samples(criterion)
        check_case_set(samples.keys(), set(listed))
        run = {
            "schema_version": SCHEMA_VERSION,
            "name": args.run,
            "source": source,
            "filter": args.filter,
            "targets": targets,
            "settings": settings,
            "samples": samples,
        }
        (staged / "run.json").write_text(json.dumps(run, indent=2, sort_keys=True) + "\n")
        staged.rename(destination)
    unit = "case" if len(samples) == 1 else "cases"
    print(f"Recorded {len(samples)} {unit} in {destination}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT, help="directory for recorded runs")
    parser.add_argument("--run", required=True, help="new run name")
    parser.add_argument("--filter", help="Criterion regular expression on benchmark IDs")
    parser.add_argument(
        "--bench",
        choices=["field", "polynomial", "metal"],
        action="append",
        help="select a benchmark target (repeatable, defaults to field and polynomial)",
    )
    parser.add_argument("--features", default="", help="Cargo features for the benchmark build")
    parser.add_argument("--sample-size", type=int)
    parser.add_argument("--warm-up-time", type=float)
    parser.add_argument("--measurement-time", type=float)
    parser.add_argument("--nresamples", type=int)
    args = parser.parse_args()
    try:
        record(args)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
