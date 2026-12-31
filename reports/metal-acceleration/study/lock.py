"""Coordinate development and timing with other kyet worktrees on this Mac."""
import fcntl
import os
import sys

if len(sys.argv) < 3 or sys.argv[1] not in {"dev", "time"}:
    raise SystemExit("usage: lock.py dev|time command [args...]")
with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock", "a") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX if sys.argv[1] == "time" else fcntl.LOCK_SH)
    os.set_inheritable(lock.fileno(), True)
    os.execvp(sys.argv[2], sys.argv[2:])
