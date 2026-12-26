"""Run one fresh, monitored process per slot. Retry purely on outside activity."""
import datetime
import fcntl
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time
from recheck import available
from watch import sample


def run(root, mode, slots):
    """Keep accepted and rejected samples, including order and host load."""
    assert not subprocess.check_output(["git", "status", "--porcelain"])
    assert not os.environ.get("MTL_DEBUG_LAYER")
    isolated = mode == "isolated"

    def ready():
        return available() and (not isolated or sample()[1] < 100)

    root.mkdir()
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    (root/"revision").write_text(rev+"\n")
    executable = "target/release/examples/alternatives"
    with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock","a") as lock:
        deadline = time.monotonic() + 1800
        with (root/"manifest.jsonl").open("w") as records:
            for slot in slots:
                for attempt in range(1, 21):
                    while time.monotonic() < deadline:
                        fcntl.flock(lock, fcntl.LOCK_EX)
                        if ready():
                            time.sleep(1)
                            if ready():
                                break
                        fcntl.flock(lock, fcntl.LOCK_UN)
                        time.sleep(2)
                    else:
                        raise SystemExit("No quiet slot")
                    args = [executable, "--resident" if isolated else "--"+mode]
                    if mode == "blocked":
                        assert 1 <= slot <= 22
                        args.append(f"--rotation={(slot-1)//2}")
                    if mode == "resident" or isolated:
                        assert 1 <= slot <= 8
                        args.append(f"--rotation={slot-1}")
                    elif slot % 2 == 0:
                        args.append("--reverse")
                    prefix = f"{mode}-{slot}-{attempt}"
                    status = []
                    utc = datetime.datetime.now(datetime.timezone.utc).isoformat()
                    with (root/(prefix+".tsv")).open("w") as out, (root/(prefix+".log")).open("w") as log:
                        child = subprocess.Popen(args, stdout=out, stderr=log, pass_fds=(lock.fileno(),))
                        while True:
                            status.append(sample())
                            if child.poll() is not None:
                                break
                            time.sleep(0.5)
                        assert child.returncode == 0
                    fcntl.flock(lock, fcntl.LOCK_UN)
                    accepted = all(row[3] == 0 and row[5] <= 10 for row in status)
                    if isolated:
                        external = statistics.median(row[1] - row[2] for row in status)
                        accepted = accepted and external < 100
                    records.write(json.dumps(dict(prefix=prefix, revision=rev, utc=utc, args=args,
                                                  accepted=accepted, load=status))+"\n")
                    records.flush()
                    print(prefix, accepted, len(status), flush=True)
                    if accepted:
                        (root/f"{mode}-{slot}.tsv").symlink_to(prefix+".tsv")
                        break
                else:
                    raise SystemExit("Repeated interference")


if __name__=="__main__":
    run(Path(sys.argv[1]), sys.argv[2], list(map(int, sys.argv[3:])))
