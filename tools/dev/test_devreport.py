"""Tests of devreport.py on hand-written logs and captures (no game, no GPU).

    python -m unittest discover -s tools/dev -p "test_*.py" -v

The fixtures in fixtures/ copy the wording of the lines larp prints (each
parser in devreport.py names its source line); their numbers are made up.
"""

import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import devreport  # noqa: E402

FIX = HERE / "fixtures"


def fixture(name: str) -> str:
    return (FIX / name).read_text(encoding="utf-8")


def run_folder(root: Path, name: str, log: str, meta: dict, presentmon: str | None = None,
               samples: str | None = None) -> Path:
    d = root / name
    d.mkdir(parents=True)
    shutil.copy(FIX / log, d / "play.log")
    (d / "meta.json").write_text(json.dumps(meta), encoding="utf-8")
    if presentmon:
        shutil.copy(FIX / presentmon, d / "presentmon.csv")
    if samples:
        shutil.copy(FIX / samples, d / "samples.csv")
    return d


class StartupTests(unittest.TestCase):
    def test_cold_start_times_and_pipeline_counts(self):
        p = devreport.parse_log(fixture("play-cold.txt"))
        st = p["startup"]
        self.assertEqual(st["from"], "first log line")
        self.assertEqual(st["device_ready_s"], 1.8)
        self.assertEqual(st["menu_input_s"], 1722.0)  # 17:00:01 -> 17:28:43
        self.assertIsNone(st["render_phases_s"])
        self.assertEqual(st["queued_to_menu_input_s"], 1720.0)
        pl = p["pipelines"]
        self.assertEqual(pl["queued"], 0)
        self.assertEqual(pl["created_without_blob"], 60110)
        self.assertEqual(pl["loaded_with_blob"], 0)
        self.assertEqual(pl["shader_cache_misses"], 31000)
        self.assertEqual(pl["translating_s"], 5210.4)
        # The frame line before the world is not a world frame.
        self.assertIsNone(p["log_frames"])

    def test_times_count_from_launch_when_dev_ps1_recorded_it(self):
        launch = devreport.utc("2026-12-10T17:59:58.0000000Z")
        st = devreport.parse_log(fixture("play-warm.txt"), launch)["startup"]
        self.assertEqual(st["from"], "launch")
        self.assertEqual(st["menu_input_s"], 33.0)
        self.assertEqual(st["render_phases_s"], 72.0)

    def test_a_launch_time_the_log_contradicts_is_not_used(self):
        # A log line an hour before dev.ps1 says it launched: another clock, or another run's log.
        launch = devreport.utc("2026-12-10T19:00:00Z")
        st = devreport.parse_log(fixture("play-warm.txt"), launch)["startup"]
        self.assertEqual(st["from"], "first log line")
        self.assertEqual(st["menu_input_s"], 30.0)

    def test_warm_start_reads_blob_and_manifest_counts(self):
        pl = devreport.parse_log(fixture("play-warm.txt"))["pipelines"]
        self.assertEqual((pl["listed"], pl["loaded_with_blob"], pl["created_without_blob"]), (84000, 84000, 0))
        self.assertEqual(pl["manifest_skipped"], 83000)
        self.assertEqual(pl["render_setup_wait_ms"], 0)
        self.assertEqual(pl["queue_ms"], 310)

    def test_an_empty_log_gives_nulls_not_numbers(self):
        p = devreport.parse_log("")
        self.assertIsNone(p["startup"]["menu_input_s"])
        self.assertIsNone(p["startup"]["from"])
        self.assertIsNone(p["log_frames"])
        self.assertIsNone(p["audio"])
        self.assertIsNone(p["memory"]["peak_vram_mb"])


class LogFrameTests(unittest.TestCase):
    def test_world_windows_memory_audio(self):
        p = devreport.parse_log(fixture("play-warm.txt"))
        lf = p["log_frames"]
        self.assertEqual(lf["windows"], 3)
        self.assertEqual(lf["frames"], 895)
        self.assertEqual(lf["median_window_p99_ms"], 24.0)
        self.assertEqual(lf["worst_ms"], 55.0)
        self.assertEqual(lf["gpu_busy_percent_median"], 88)
        self.assertEqual(lf["gpu_wait_ms_median"], 9.1)
        self.assertEqual(p["memory"]["peak_vram_mb"], 9300)
        self.assertEqual(p["memory"]["peak_vram_budget_percent"], 61.6)
        self.assertEqual(p["memory"]["peak_process_commit_mb"], 11234)
        self.assertEqual(p["audio"]["underruns"], 2)
        self.assertEqual(p["audio"]["underrun_blocks"], 3)
        self.assertEqual(p["frame_generation"]["generated_each"], 0)
        self.assertEqual(lf["displayed_fps_estimate"], lf["native_fps"])

    def test_a_capture_window_limits_the_frame_figures(self):
        start = devreport.utc("2026-12-10T18:01:19Z")
        end = devreport.utc("2026-12-10T18:01:21Z")
        p = devreport.parse_log(fixture("play-warm.txt"), window=(start, end))
        self.assertEqual(p["log_frames"]["windows"], 1)
        self.assertEqual(p["log_frames"]["frames"], 290)
        self.assertEqual(p["audio"]["underruns_in_window"], 0)
        self.assertEqual(p["window"]["start"], "2026-12-10T18:01:19Z")

    def test_frame_lines_without_interval_lines_still_give_native_fps(self):
        # VODKA and older logs print the frame line but not "times between presents".
        log = "\n".join(line for line in fixture("play-warm.txt").splitlines() if "times between presents" not in line)
        lf = devreport.parse_log(log)["log_frames"]
        self.assertEqual(lf["native_fps"], round((60.0 + 58.0 + 61.0) / 3, 2))
        self.assertIsNone(lf["median_window_p99_ms"])

    def test_frame_generation_from_the_log(self):
        p = devreport.parse_log(fixture("play-fg.txt"))
        fg = p["frame_generation"]
        self.assertEqual((fg["generated_each"], fg["generator"], fg["said_in_log"]), (1, "DLSS", True))
        self.assertTrue(fg["changed_in_window"])
        self.assertEqual(p["log_frames"]["displayed_fps_estimate"], round(p["log_frames"]["native_fps"] * 2, 2))
        off = fixture("play-fg.txt") + (
            "2026-12-10T20:01:04.000000Z  INFO larp_gpu::dlssfg: frame generation: off; the title's frames are presented as they are\n")
        self.assertEqual(devreport.parse_log(off)["frame_generation"]["generated_each"], 0)

    def test_a_crash_and_device_removal(self):
        p = devreport.parse_log(fixture("play-crash.txt"))
        self.assertTrue(p["exit"]["device_removed"])
        self.assertTrue(p["exit"]["crash"] or p["exit"]["device_removed"])
        self.assertEqual(p["exit"]["title_exit_code"], -2005270523)


class PresentMonTests(unittest.TestCase):
    def rows(self):
        return devreport.report.read_csv(FIX / "presentmon-fg.csv")

    def test_native_is_rendered_over_generated_plus_one_when_presentmon_cannot_tell(self):
        m = devreport.presentmon_metrics(self.rows(), generated_each=1)
        self.assertEqual(m["frames_rendered"], 40)
        self.assertEqual(m["frames_generated"], 0)
        self.assertEqual(m["native_fps"], round(m["avg_fps"] / 2, 1))
        self.assertEqual(m["presented_fps"], m["avg_fps"])
        # Two presents with DisplayedTime NA were not displayed.
        self.assertEqual(m["displayed_fps"], round(38 / (39 * 8.3 + 40.0) * 1000, 1))
        self.assertEqual(m["stutters"], 1)
        self.assertEqual(m["p99_9_ms"], 40.0)

    def test_generated_frames_presentmon_labels_are_not_native(self):
        rows = self.rows()
        for r in rows[::2]:
            r["FrameType"] = "Intel XeSS-FG"
        m = devreport.presentmon_metrics(rows, generated_each=1)
        self.assertEqual(m["frames_generated"], 20)
        self.assertEqual(m["native_fps"], m["avg_fps"])

    def test_stutters_follow_the_recent_frames_not_the_whole_run(self):
        steady = [10.0] * 40 + [25.0] + [10.0] * 10
        self.assertEqual(devreport.stutters(steady), 1)
        # A scene that settles at 30 ms is not a run of stutters.
        settle = [10.0] * 40 + [30.0] * 40
        self.assertLessEqual(devreport.stutters(settle), 15)
        self.assertEqual(devreport.stutters([10.0] * 40 + [13.0]), 0)  # under the 4 ms floor


class SampleTests(unittest.TestCase):
    def test_capture_phase_utilization_and_whole_run_peaks(self):
        rows = devreport.read_samples(FIX / "samples.csv")
        m = devreport.sample_metrics(rows)
        self.assertEqual(m["capture_samples"], 3)
        self.assertEqual(m["cpu_percent_p50"], 20.0)
        self.assertEqual(m["gpu_3d_percent_p50"], 88.0)  # blank cells skipped
        self.assertEqual(m["peak_working_set_mb"], 9950.0)  # after the capture too
        self.assertEqual(m["peak_gpu_dedicated_mb"], 9300.0)


class SessionTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_session_holds_no_paths_or_names(self):
        meta = {"label": "main", "cache": "warm", "exe_sha256": "ab" * 32,
                "env": {"LARP_FRAME_RATE": "1000", "LARP_CACHE_DIR": "C:\\Users\\someone\\cache", "PATH": "x"},
                "exe_path": "C:\\Users\\someone\\chocolate.exe"}
        d = run_folder(self.root, "r1", "play-warm.txt", meta)
        with (d / "play.log").open("a", encoding="utf-8") as f:
            f.write("2026-12-10T18:03:00.000000Z  WARN larp::mods: skipped C:\\Users\\someone\\mods\\x.dll\n")
            f.write("console        C:\\Users\\someone\\x\n")
        s = devreport.session(d)
        text = json.dumps(s)
        for private in ("someone", "Users", "PATH", "exe_path"):
            self.assertNotIn(private, text)
        self.assertEqual(s["settings"], {"LARP_FRAME_RATE": "1000"})
        self.assertNotIn("console", s["system"])
        self.assertIn("Example GPU", s["system"]["gpu"])
        self.assertEqual(s["schema"], "chocolate-dev-session/1")

    def test_session_uses_the_capture_window_and_exit_from_meta(self):
        meta = {"label": "main", "cache": "warm", "launch_utc": "2026-12-10T18:00:00Z",
                "capture_start_utc": "2026-12-10T18:01:16Z", "capture_end_utc": "2026-12-10T18:01:30Z",
                "exit_code": -1, "stopped_by_script": True}
        d = run_folder(self.root, "r1", "play-warm.txt", meta)
        s = devreport.session(d)
        self.assertEqual(s["log_frames"]["windows"], 2)
        self.assertEqual(s["audio"]["underruns_in_window"], 2)
        self.assertEqual(s["startup"]["menu_input_s"], 31.0)
        self.assertTrue(s["exit"]["stopped_by_script"])
        self.assertIsNone(s["presentmon"])

    def test_cli_session_and_compare(self):
        dirs = []
        order = ["A", "B", "B", "A", "A", "B"]
        for i, label in enumerate(order):
            log = "play-warm.txt" if label == "A" else "play-fg.txt"
            dirs.append(run_folder(self.root, f"{i}-{label}", log, {"label": label, "cache": "warm", "run_index": i},
                                   presentmon="presentmon-fg.csv" if label == "B" else None))
        dirs.append(run_folder(self.root, "7-A-cold", "play-cold.txt", {"label": "A", "cache": "cold", "run_index": 7}))
        self.assertEqual(devreport.main(["session", str(dirs[0])]), 0)
        self.assertTrue((dirs[0] / "session.md").is_file())
        out = self.root / "cmp"
        self.assertEqual(devreport.main(["compare", *map(str, dirs), "--out", str(out)]), 0)
        c = json.loads((out / "compare.json").read_text(encoding="utf-8"))
        self.assertEqual(list(c["groups"]), ["A (warm)", "B (warm)", "A (cold)"])
        self.assertTrue(c["groups"]["A (warm)"]["comparable"])
        self.assertFalse(c["groups"]["A (cold)"]["comparable"])
        self.assertEqual(c["groups"]["B (warm)"]["run_order"], [1, 2, 5])
        menu = next(r for r in c["metrics"] if r["key"] == "startup.menu_input_s")
        self.assertEqual(menu["groups"]["A (warm)"]["median"], 30.0)
        self.assertEqual(menu["groups"]["B (warm)"]["median"], 28.0)
        self.assertEqual(menu["groups"]["B (warm)"]["change_percent"], round(100 * (28 - 30) / 30, 1))
        self.assertEqual(menu["groups"]["A (cold)"]["median"], 1722.0)
        native = next(r for r in c["metrics"] if r["key"] == "presentmon.native_fps")
        self.assertIsNone(native["groups"]["A (warm)"])
        md = (out / "compare.md").read_text(encoding="utf-8")
        self.assertIn("fewer than 3 runs: not comparable", md)
        self.assertIn("| Time to menu input (s) (lower is better) |", md)


if __name__ == "__main__":
    unittest.main()
