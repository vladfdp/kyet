import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from run_data import SCHEMA_VERSION

REPORT = Path(__file__).with_name("report.py")


class ReportTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def save(self, name, cases, *, settings=None, elapsed=20, units=2):
        path = self.root / name
        path.mkdir()
        (path / "run.json").write_text(json.dumps({
            "schema_version": SCHEMA_VERSION,
            "name": name,
            "settings": {} if settings is None else settings,
            "samples": {
                case: {
                    "times": [elapsed] * 10,
                    "iters": [2] * 10,
                    "sampling_mode": "Flat",
                    "throughput": {"Elements": units},
                }
                for case in cases
            },
        }))

    def report(self, *args):
        return subprocess.run(
            [sys.executable, str(REPORT), "--root", str(self.root), *args],
            capture_output=True,
            text=True,
        )

    def test_reads_snapshot_even_if_raw_directory_changes(self):
        self.save("after", ["case"])
        raw = self.root / "after" / "criterion" / "stale" / "new"
        raw.mkdir(parents=True)
        (raw / "sample.json").write_text("{}")
        result = self.report("--run", "after")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 2)
        self.assertIn("case\t10.0000\t10.0000\t10\t10\t5.0000\telements", result.stdout)

    def test_rejects_directory_without_completed_run(self):
        (self.root / "new").mkdir()
        result = self.report("--run", "new")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("no recorded run", result.stderr)

    def test_comparison_requires_same_case_set_within_filter(self):
        self.save("before", ["add", "mul"])
        self.save("after", ["mul"], elapsed=24)
        result = self.report("--run", "after", "--against", "before")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("missing cases: add", result.stderr)

        result = self.report("--run", "after", "--against", "before", "--filter", "^mul$")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(result.stdout.endswith("\t+20.00\n"))

    def test_distinguishes_mode_changes_from_revision_changes(self):
        for name, mode, revision in [("before", "reference", "a"), ("after", "default", "b")]:
            self.save(name, ["sumcheck/product/total/8", "field/mul"])
            path = self.root / name / "run.json"
            data = json.loads(path.read_text())
            data["source"] = {"sumcheck": mode, "revision": revision}
            path.write_text(json.dumps(data))
        args = ["--run", "after", "--against", "before"]
        comparison = self.report(*args)
        self.assertEqual(comparison.returncode, 0)
        self.assertIn("reference -> default", comparison.stderr)
        self.assertIn("both revision and sumcheck mode changed", comparison.stderr)
        self.assertEqual(self.report(*args, "--filter", "^field/").stderr, "")

    def test_rejects_different_builds(self):
        self.save("before", ["mul"], settings={"Cargo features": []})
        self.save("after", ["mul"], settings={"Cargo features": ["gf256/no-xmul"]})
        result = self.report("--run", "after", "--against", "before")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("different Cargo features", result.stderr)

    def test_rejects_different_throughput_for_same_case(self):
        self.save("before", ["mul"])
        self.save("after", ["mul"], units=4)
        result = self.report("--run", "after", "--against", "before")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("mul: incompatible throughput", result.stderr)


if __name__ == "__main__":
    unittest.main()
