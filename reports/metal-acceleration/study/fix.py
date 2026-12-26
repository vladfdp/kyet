"""Run paired Metal Criterion trials in two isolated source exports."""
import datetime
import json
import os
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path("benches").resolve()))
import record
import report

def snapshot():
    """Capture aggregate host counters and power source without device identifiers."""
    def output(*args):
        return subprocess.check_output(args, text=True)
    return {
        "utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "power": output("pmset", "-g", "batt").splitlines()[0],
        "mode": [s.strip() for s in output("pmset", "-g", "custom").splitlines() if "lowpowermode" in s],
        "vm": [s for s in output("vm_stat").splitlines() if "Swap" in s or "page size" in s],
    }


def main(root):
    """Run an evaluation-only control with balanced order."""
    root = root.resolve()
    options = {"warm-up-time": 0.2, "measurement-time": 0.6, "sample-size": 30, "nresamples": 10000}
    flags = [x for k, v in options.items() for x in ("--" + k, str(v))]
    assert not os.environ.get("MTL_DEBUG_LAYER")
    info = {}
    settings = record.run_settings([], options)
    for key in "ab":
        src = root/key
        rev = (src/"revision").read_text().strip()
        record.WORKSPACE = src
        assert record.run_settings([], options) == settings
        binary, = [p for p in (src/"target/release/deps").glob("metal-*") if os.access(p, os.X_OK)]
        info[key] = {"revision": rev, "binary": record.digest(binary),
                     "archive": record.digest(root/(key+".tar"))}
        assert (src/"test").read_text().count("Success") == 6
        expected = [s.removesuffix(": benchmark") for s in (src/"list").read_text().splitlines() if s.endswith(": benchmark")]
        assert len(expected) == 6
    data = {"settings": settings, "source": info, "runs": []}
    output = root/"paired.json"
    assert not output.exists()
    for cohort, pattern in [("eval", "^metal/evaluate/b2-n16/")]:
        cases = {s for s in expected if re.search(pattern, s)}
        previous = None
        for pair, order in enumerate(["ab","ba","ba","ab"]*3, 1):
            if len(sys.argv) > 2 and int(sys.argv[2]) != pair:
                continue
            for key in order:
                name = f"{cohort}-{pair:02}-{key}"
                src = root/key
                dest = root/name
                dest.mkdir()
                start = snapshot()
                cmd = ["cargo", "bench", "--locked", "--workspace", "--bench", "metal", "--", *flags]
                if pattern:
                    cmd.append(pattern)
                with (dest/"log").open("w") as log:
                    subprocess.run(cmd, check=True, cwd=src, stdout=log, stderr=log,
                                   env=dict(os.environ, CRITERION_HOME=str(dest/"criterion")))
                assert "Compiling " not in (dest/"log").read_text()
                samples = record.read_samples(dest/"criterion")
                record.check_case_set(samples.keys(), cases)
                run = dict(schema_version=1, name=name, source=info[key], filter=pattern or None,
                           targets=["metal"], settings=settings, samples=samples)
                if previous:
                    report.check_compatibility(run, previous, samples, previous["samples"])
                previous = run
                (dest/"run.json").write_text(json.dumps(run))
                data["runs"].append(dict(name=name, order=order, start=start, end=snapshot(), samples=samples))
                output.write_text(json.dumps(data, separators=(",",":"))+"\n")
                print(name, *(f"{k.split('/')[-1]}={v[1]/1000:.1f}" for k,v in sorted(report.summarize(samples).items()) if "evaluate" in k), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
