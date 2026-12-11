"""Tests of report.py on synthetic PresentMon captures (no game, no GPU).

    python3 -m unittest discover -s tools/bench -p 'test_*.py'
"""

import json
import random
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import report  # noqa: E402


def write_capture(path: Path, frame_times, generated=0):
    lines = ["Application,FrameType,FrameTime,CPUStartTime"]
    t = 0.0
    for ft in frame_times:
        t += ft / 1000
        lines.append(f"x.exe,Application,{ft:.4f},{t:.6f}")
    for _ in range(generated):
        lines.append(f"x.exe,FrameGeneration,1.0,{t:.6f}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def bench_folder(root: Path, runs=3):
    rng = random.Random(7)
    for i in range(1, runs + 1):
        ft = [16.0 + rng.random() * 4 for _ in range(3000)] + [60.0, 80.0]
        write_capture(root / f"run{i}.csv", ft, generated=100)
    meta = {
        "runner": "chocolate",
        "route": "city-drive",
        "preset": "balanced 1440p",
        "cold_cache": False,
        "seconds": 60,
        "runner_exe": "C:\\Users\\someone\\chocolate\\bin\\chocolate.exe",
        "runner_sha256": "AB" * 32,
        "game_exe": "E:\\Games\\title\\title.exe",
        "env": {"LARP_FRAME_RATE": "60", "LARP_CACHE_DIR": "D:\\cache", "PATH": "x"},
        "system": {
            "computer": "DESKTOP-PRIVATE",
            "cpu": "Some CPU 9000",
            "cores": 16,
            "threads": 32,
            "ram_gb": 63.6,
            "os": "Microsoft Windows 11 Pro 10.0.26100 build 26100",
            "gpus": [{"name": "Some GPU", "driver": "32.0.15.0", "vram_gb": 16.0, "mode": "2560x1440@165Hz"}],
            "pagefile_mb": 8192,
            "power_plan": "GUID: x (Balanced)",
        },
        "target": {"avg_fps": 40, "p99_ms": 25, "spike_ms": 50},
    }
    (root / "meta.json").write_text(json.dumps(meta), encoding="utf-8")


class ReportTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        bench_folder(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def test_metrics_match_bench_ps1_definitions(self):
        rows = [{"FrameTime": str(v), "FrameType": "Application"} for v in [10, 20, 30, 40]]
        rows.append({"FrameTime": "1", "FrameType": "FrameGeneration"})
        m = report.measure_rows(rows)
        self.assertEqual(m["frames_rendered"], 4)
        self.assertEqual(m["frames_generated"], 1)
        self.assertEqual(m["avg_fps"], 40.0)  # 4 frames in 100 ms
        self.assertEqual(m["p50_ms"], 20.0)  # nearest rank: ceil(0.5*4)-1 = 1
        self.assertEqual(m["p99_ms"], 40.0)
        self.assertEqual(m["low1_fps"], 25.0)  # the slowest frame: 40 ms

    def test_a_report_holds_no_private_data(self):
        r = report.make(self.root)
        text = json.dumps(r)
        for private in ("DESKTOP-PRIVATE", "someone", "E:\\\\Games", "D:\\\\cache", "power_plan", "pagefile", "PATH"):
            self.assertNotIn(private, text)
        self.assertEqual(r["settings"], {"LARP_FRAME_RATE": "60"})
        self.assertEqual(r["system"]["gpus"][0]["name"], "Some GPU")

    def test_a_report_with_its_captures_is_verified(self):
        r = report.make(self.root)
        self.assertEqual(report.check(r, self.root), {"status": "verified", "problems": []})
        self.assertEqual(report.check(r)["status"], "self-reported")
        self.assertTrue(r["summary"]["comparable"])

    def test_an_edited_number_is_rejected(self):
        r = report.make(self.root)
        r["runs"][0]["avg_fps"] += 15
        v = report.check(r, self.root)
        self.assertEqual(v["status"], "rejected")
        self.assertTrue(any("disagree" in p or "avg_fps" in p for p in v["problems"]), v)

    def test_an_edited_capture_is_rejected(self):
        r = report.make(self.root)
        write_capture(self.root / "run2.csv", [8.0] * 3000)
        v = report.check(r, self.root)
        self.assertEqual(v["status"], "rejected")
        self.assertIn("run 2: the CSV's hash differs", v["problems"])

    def test_consistent_edits_without_captures_are_still_only_self_reported(self):
        r = report.make(self.root)
        self.assertEqual(report.check(r)["status"], "self-reported")

    def test_out_of_order_percentiles_are_rejected(self):
        r = report.make(self.root)
        r["runs"][1]["p95_ms"] = r["runs"][1]["p99_ms"] + 1
        self.assertEqual(report.check(r)["status"], "rejected")

    def test_a_path_in_a_report_is_rejected(self):
        r = report.make(self.root)
        r["preset"] = "C:\\Users\\someone"
        self.assertEqual(report.check(r)["status"], "rejected")

    def test_make_writes_json_and_markdown(self):
        out = self.root / "out"
        self.assertEqual(report.main(["make", str(self.root), "--out", str(out)]), 0)
        md = (out / "community-report.md").read_text(encoding="utf-8")
        self.assertIn("Status: **verified**", md)
        self.assertIn("| 1 |", md)
        self.assertEqual(report.main(["check", str(out / "community-report.json"), "--csv", str(self.root)]), 0)

    def test_fewer_than_three_runs_are_not_comparable(self):
        (self.root / "run3.csv").unlink()
        self.assertFalse(report.make(self.root)["summary"]["comparable"])


if __name__ == "__main__":
    unittest.main()
