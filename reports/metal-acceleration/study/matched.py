"""Collect an uncontaminated set of complete adjacent Criterion pairs."""
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from recheck import available
from watch import sample


def run(old, dest):
    """Retry a whole pair if a competing benchmark or compiler was observed."""
    dest.mkdir()
    study = Path(__file__).parent
    attempts = []
    result = None
    with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock","a") as lock:
        deadline = time.monotonic() + 1800
        for slot in range(1,13):
            for attempt in range(1,21):
                while time.monotonic() < deadline:
                    fcntl.flock(lock, fcntl.LOCK_EX)
                    if available():
                        time.sleep(1)
                        if available():
                            break
                    fcntl.flock(lock, fcntl.LOCK_UN)
                    time.sleep(2)
                else:
                    raise SystemExit("No quiet slot")
                root = dest/f"pair-{slot}-{attempt}"
                root.mkdir()
                for path in ["a", "b", "a.tar", "b.tar"]:
                    (root / path).symlink_to((old / path).resolve())
                status = []
                child = subprocess.Popen([sys.executable, study/"fix.py",root,str(slot)],
                                         pass_fds=(lock.fileno(),))
                while True:
                    status.append(sample())
                    if child.poll() is not None:
                        break
                    time.sleep(0.5)
                fcntl.flock(lock, fcntl.LOCK_UN)
                assert child.returncode == 0
                data = json.loads((root/"paired.json").read_text())
                rows = data.pop("runs")
                assert len(rows)==2
                if result is None:
                    result = dict(data, runs=[])
                assert all(data[k]==result[k] for k in data)
                accepted = all(t[3]==0 and t[5]<=10 for t in status)
                record = dict(slot=slot, attempt=attempt, accepted=accepted, load=status)
                if accepted:
                    result["runs"].extend(rows)
                else:
                    record["rejected"]=rows
                attempts.append(record)
                (dest/"attempts.json").write_text(json.dumps(attempts,separators=(",",":"))+"\n")
                (dest/"paired.json").write_text(json.dumps(result,separators=(",",":"))+"\n")
                print(slot, attempt, accepted, flush=True)
                if accepted:
                    break
            else:
                raise SystemExit("Repeated interference")


if __name__=="__main__":
    run(Path(sys.argv[1]),Path(sys.argv[2]))
