#!/usr/bin/env python3
"""Summaries of local profiling runs (tools/dev/dev.ps1), and their comparison.

    python tools/dev/devreport.py session <run folder>
    python tools/dev/devreport.py compare <run folder> <run folder> ... [--out <folder>]

`session` reads one folder dev.ps1 wrote:

  meta.json        what dev.ps1 knew: label, cache mode, exe SHA-256, launch and
                   capture times (UTC), exit code, whether it stopped the run;
  play.log         the runner's standard output (larp's log);
  presentmon.csv   optional, PresentMon's capture of the process;
  samples.csv      optional, dev.ps1's once-a-second process samples;

and writes session.json (schema "chocolate-dev-session/1") and session.md beside
them. Every figure comes from a line larp already prints; each parser names the
source line it reads. A figure the log or capture does not hold is null, never
guessed.

`compare` groups sessions by label and cache mode, and gives for each metric the
median over that group's runs with its min and max, and the change of each
group's median against the first group's. Groups with fewer than 3 runs are
marked: the AGENTS.md timing rule asks for alternating runs and medians.

Nothing here starts a program, reads a game file, or sends anything anywhere.
Reports hold no paths, user, computer or host names: strings pass through
tools/measure/analyze.py's redact(), and LARP_* settings through
tools/bench/report.py's public_env().

Python 3.10+, standard library only.
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import re
import statistics
import sys
from datetime import datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
for _sub in ("bench", "frame-report", "measure"):
    sys.path.insert(0, str(HERE.parent / _sub))

import analyze  # noqa: E402  tools/measure: crash and device-removal markers, redact()
import frame_report  # noqa: E402  tools/frame-report: the 5 s frame windows, log timestamps
import report  # noqa: E402  tools/bench: PresentMon frame times, percentiles, public_env()

SCHEMA = "chocolate-dev-session/1"
COMPARE_SCHEMA = "chocolate-dev-compare/1"

ANSI = re.compile(r"\x1b\[[0-9;]*m")
# tracing's default line: "<UTC>  INFO <target>: <message> key=value ...".
EVENT = re.compile(r"^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+(TRACE|DEBUG|INFO|WARN|ERROR)\s+(\S+?): (.*)$")

# apps/chocolate/src/startup_report.rs MARKERS, which name these lines; the
# messages come from crates/larp-gpu/src/host.rs ("host device: D3D12 device
# made") and crates/larp-gpu/src/pipeline/make.rs (the three "pipelines:" lines).
STARTUP_MARKERS = (
    ("device_ready_s", "host device: D3D12 device made"),
    ("pipelines_queued_s", "pipelines: those of the title's creations in earlier runs are queued"),
    ("menu_input_s", "pipelines: every queued one is made, the title gets its input"),
    ("render_phases_s", "pipelines: the title's render phases are built"),
)
# Fields of those lines (make.rs `tracing::info!` keys).
QUEUED_FIELDS = ("listed", "queued", "quad_mask_variants", "without_a_stored_shader")
INPUT_FIELDS = (
    "made",
    "resident_graphics",
    "loaded_with_blob",
    "skipped_with_blob",
    "created_without_blob",
    "manifest_skipped",
    "translating_s",
    "waiting_for_translations_s",
    "workers_making_s",
    "pipeline_queue_peak",
    "shader_cache_hits",
    "shader_cache_misses",
)
# make.rs say_drained, a debug line (diagnostics builds): pipelines made in play.
DRAINED_FIELDS = ("created_in_play", "created_in_play_compiled", "compiled_longest_ms", "blocked_ms_total")
# host.rs Meter: "{fps} fps, {ms} ms/frame ({cpu} ms preparing: ...; {gpu} ms on the GPU; ...), ...; {busy}".
FRAME_LINE = re.compile(r"^([\d.]+) fps, ([\d.]+) ms/frame")
GPU_WAIT = re.compile(r"; ([\d.]+) ms on the GPU")
BUSY = re.compile(r"the card about (\d+)% busy")
# crates/larp-gpu/src/dlssfg.rs: "<name> frame generation: on, N generated to each frame of the title (Mx)"
# and "frame generation: off; the title's frames are presented as they are".
FG_ON = re.compile(r"(\S+) frame generation: on, (\d+) generated to each frame of the title")
FG_OFF = "frame generation: off; the title's frames are presented as they are"
# crates/larp-hle/src/modules/audio.rs report_underruns (at most every 30 s, only when the counts moved).
XMA_LINE = "XMA audio: the mixer read blocks not decoded yet"
# crates/larp-gpu/src/sessionwatch.rs minute line: "..., the process's commit <MB> (+d), ...".
COMMIT = re.compile(r"the process's commit (\d+)")
# apps/chocolate/src/header.rs (and host.rs card_line for gpu): 15-column labels.
SYSTEM_FIELDS = (("larp           ", "build"), ("os             ", "os"), ("console        ", "console"),
                 ("cpu            ", "cpu"), ("gpu            ", "gpu"), ("memory         ", "memory"))

# Stutter: a rendered frame at least STUTTER_TIMES the median of the STUTTER_WINDOW
# frames before it and at least STUTTER_MIN_MS longer than that median.
STUTTER_WINDOW = 30
STUTTER_TIMES = 2.0
STUTTER_MIN_MS = 4.0


def field(message: str, key: str):
    m = re.search(r"(?:^|\s)" + re.escape(key) + r"=(-?[\d.]+)(?=\s|$)", message)
    if not m:
        return None
    text = m.group(1)
    try:
        return int(text) if re.fullmatch(r"-?\d+", text) else float(text)
    except ValueError:
        return None


def utc(text: str | None) -> datetime | None:
    if not text:
        return None
    try:
        return frame_report.time_bound(text)[0]
    except ValueError:
        return None


def read_log(path: Path) -> str:
    with path.open(encoding=frame_report.log_encoding(path), errors="replace") as f:
        return f.read()


def events(text: str):
    """(time, level, target, message) of each timestamped tracing line."""
    for raw in text.splitlines():
        m = EVENT.match(ANSI.sub("", raw).strip())
        if m:
            at = utc(m.group(1))
            if at is not None:
                yield at, m.group(2), m.group(3), m.group(4)


def system_lines(text: str) -> dict:
    """The summary lines a run starts with, as startup_report.rs reads them."""
    out = {}
    for raw in text.splitlines():
        line = ANSI.sub("", raw)
        for prefix, key in SYSTEM_FIELDS:
            if line.startswith(prefix) and key not in out:
                value = line[len(prefix):].strip()
                if value and not re.search(r"[\\/]|\S@\S|[\x00-\x1f]", value):
                    out[key] = value[:200]
    return out


def parse_log(text: str, launch: datetime | None = None, window: tuple | None = None) -> dict:
    """Everything a session takes from play.log. `launch` is when dev.ps1 started
    the runner; without it, times count from the first timestamped line.
    `window` (start, end) limits the frame, audio-window and FG figures."""
    first = None
    marks: dict[str, datetime] = {}
    queued_fields: dict = {}
    input_fields: dict = {}
    render_wait_ms = None
    drained: dict = {}
    frame_lines = []  # (t, fps, ms, gpu_wait_ms, busy)
    fg_changes = []  # (t, generated_each, generator)
    vram = []  # (used, budget)
    commit = []
    xma = []  # (t, underruns, blocks, slow, total_underruns, total_slow)
    for at, _level, _target, message in events(text):
        first = first or at
        msg = message.strip()
        for key, prefix in STARTUP_MARKERS:
            if msg.startswith(prefix) and key not in marks:
                marks[key] = at
                if key == "pipelines_queued_s":
                    queued_fields = {k: field(msg, k) for k in QUEUED_FIELDS}
                    queued_fields["ms"] = field(msg, "ms")
                elif key == "menu_input_s":
                    input_fields = {k: field(msg, k) for k in INPUT_FIELDS}
                elif key == "render_phases_s":
                    render_wait_ms = field(msg, "ms")
        if msg.startswith("host pipelines: all made"):
            drained = {k: field(msg, k) for k in DRAINED_FIELDS}
        m = FRAME_LINE.match(msg)
        if m:
            gpu = GPU_WAIT.search(msg)
            busy = BUSY.search(msg)
            frame_lines.append((at, float(m.group(1)), float(m.group(2)),
                                float(gpu.group(1)) if gpu else None, int(busy.group(1)) if busy else None))
        m = FG_ON.search(msg)
        if m:
            fg_changes.append((at, int(m.group(2)), m.group(1)))
        elif FG_OFF in msg:
            fg_changes.append((at, 0, None))
        if "card memory, the system's count:" in msg:
            used = frame_report.number(msg, frame_report.MEMORY["vram_used_mb"])
            budget = frame_report.number(msg, frame_report.MEMORY["vram_budget_mb"])
            if used is not None:
                vram.append((used, budget))
        if msg.startswith("session watch"):
            c = COMMIT.search(msg)
            if c:
                commit.append(int(c.group(1)))
        if msg.startswith(XMA_LINE):
            xma.append((at, *(field(msg, k) or 0 for k in
                              ("underruns", "blocks", "slow_passes", "total_underruns", "total_slow_passes"))))

    # dev.ps1's launch time, unless the log's clock disagrees with it (a log
    # line more than a minute before the launch): then the first line.
    if launch is not None and first is not None and first < launch - timedelta(minutes=1):
        launch = None
    origin = launch or first
    startup = {key: None for key, _ in STARTUP_MARKERS}
    if origin is not None:
        for key, at in marks.items():
            startup[key] = round((at - origin).total_seconds(), 2)
    startup["from"] = "launch" if launch else ("first log line" if first else None)
    if "pipelines_queued_s" in marks and "menu_input_s" in marks:
        startup["queued_to_menu_input_s"] = round((marks["menu_input_s"] - marks["pipelines_queued_s"]).total_seconds(), 2)
    else:
        startup["queued_to_menu_input_s"] = None

    # The frame window: what dev.ps1 captured, else everything after the render
    # phases (the world). Neither: the run never reached the world (a startup
    # run), and its menu frames are no frame figures.
    start, end = window if window else (marks.get("render_phases_s"), None)
    in_world = start is not None

    def inside(at):
        return in_world and at >= start and (end is None or at < end)

    lines = [f for f in frame_lines if inside(f[0])]
    log_frames = None
    try:
        rows = list(frame_report.windows(text.splitlines(), start, end)) if in_world else []
    except ValueError:
        rows = []
    if rows:
        s = frame_report.summarize(rows)
        p99s = [r["p99"] for r in rows if r.get("p99") is not None]
        log_frames = {
            "windows": s["windows"],
            "frames": s["frames"],
            "native_fps": s["fps"],
            "median_window_p50_ms": statistics.median(r["p50"] for r in rows),
            "median_window_p95_ms": s["median_window_p95"],
            "median_window_p99_ms": statistics.median(p99s) if p99s else None,
            "worst_ms": s["worst"],
            "preparing_ms": s["prep"],
            "dropped_draws_per_frame": s["dropped"],
        }
    elif lines:
        # Older logs (and VODKA) have the frame line but no "times between presents" line.
        log_frames = {
            "windows": len(lines),
            "frames": None,
            "native_fps": round(statistics.mean(f[1] for f in lines), 2),
            "median_window_p50_ms": None,
            "median_window_p95_ms": None,
            "median_window_p99_ms": None,
            "worst_ms": None,
            "preparing_ms": None,
            "dropped_draws_per_frame": None,
        }
    if log_frames is not None:
        waits = [f[3] for f in lines if f[3] is not None]
        busy = [f[4] for f in lines if f[4] is not None]
        log_frames["gpu_wait_ms_median"] = round(statistics.median(waits), 2) if waits else None
        log_frames["gpu_busy_percent_median"] = statistics.median(busy) if busy else None

    each_at_end = [c for c in fg_changes if end is None or c[0] < end]
    fg = {
        "generated_each": each_at_end[-1][1] if each_at_end else 0,
        "generator": each_at_end[-1][2] if each_at_end else None,
        "said_in_log": bool(fg_changes),
        "changed_in_window": any(inside(c[0]) for c in fg_changes),
    }
    if log_frames is not None and log_frames["native_fps"] is not None:
        # host.rs: the caption's "(N shown)" is the title's fps times (generated + 1).
        log_frames["displayed_fps_estimate"] = round(log_frames["native_fps"] * (fg["generated_each"] + 1), 2)

    audio = None
    if xma:
        in_window = [x for x in xma if inside(x[0])]
        audio = {
            "underruns": xma[-1][4],
            "underrun_blocks": sum(x[2] for x in xma),
            "slow_decoding_passes": xma[-1][5],
            "underruns_in_window": sum(x[1] for x in in_window) if in_world else None,
            "lines": len(xma),
        }

    pipelines = {**{k: queued_fields.get(k) for k in ("listed", "queued")},
                 "queue_ms": queued_fields.get("ms"),
                 **{k: input_fields.get(k) for k in INPUT_FIELDS},
                 "render_setup_wait_ms": render_wait_ms,
                 **{k: drained.get(k) for k in DRAINED_FIELDS}}

    budgets = [100 * u / b for u, b in vram if b]
    memory = {
        "peak_vram_mb": max(u for u, _ in vram) if vram else None,
        "peak_vram_budget_percent": round(max(budgets), 1) if budgets else None,
        "peak_process_commit_mb": max(commit) if commit else None,
    }
    signals = analyze.parse_log_text(text)
    return {
        "startup": startup,
        "pipelines": pipelines,
        "frame_generation": fg,
        "log_frames": log_frames,
        "audio": audio,
        "memory": memory,
        "exit": {
            "title_exit_code": signals["title_exit_code"],
            "crash": signals["crash"],
            "device_removed": signals["device_removed"],
        },
        "window": {
            "start": start.isoformat().replace("+00:00", "Z") if start else None,
            "end": end.isoformat().replace("+00:00", "Z") if end else None,
        },
    }


def stutters(ft: list[float]) -> int:
    """Frames at least STUTTER_TIMES the median of the STUTTER_WINDOW frames
    before them and STUTTER_MIN_MS over it: a hitch against what came just before,
    which a whole-run threshold misses when the scene's frame rate changes."""
    n = 0
    for i in range(STUTTER_WINDOW, len(ft)):
        base = statistics.median(ft[i - STUTTER_WINDOW:i])
        if ft[i] >= STUTTER_TIMES * base and ft[i] - base >= STUTTER_MIN_MS:
            n += 1
    return n


def presentmon_metrics(rows: list[dict], generated_each: int = 0) -> dict:
    """bench.ps1's metrics of the rendered (Application) frames, plus p99.9,
    stutters, and presented vs displayed vs native frame rates.

    Native: the title's own frames. When larp's frame generation is on
    (`generated_each` from the log) and PresentMon labels every present
    Application, it counted larp's generated presents as the title's: the
    native rate is then the rendered rate / (generated_each + 1)."""
    m = report.measure_rows(rows)
    ft, generated = report.app_frame_times(rows)
    s = sorted(ft)
    col = report.frame_time_column(rows)
    every = report.frame_times(rows, col)
    seconds = sum(every) / 1000
    displayed = None
    if "DisplayedTime" in rows[0].keys():
        shown = 0
        for r in rows:
            try:
                v = float(r.get("DisplayedTime") or "nan")
            except ValueError:
                continue
            if v > 0 and math.isfinite(v):
                shown += 1
        displayed = round(shown / seconds, 1) if seconds > 0 else None
    if generated_each > 0 and generated == 0:
        native = round(m["avg_fps"] / (generated_each + 1), 1)
        native_from = f"rendered / {generated_each + 1}: the log says frame generation was on and PresentMon labelled every present Application"
    else:
        native = m["avg_fps"]
        native_from = "rendered (PresentMon FrameType Application)"
    m.update({
        "p99_9_ms": round(report.percentile(s, 99.9), 2),
        "stutters": stutters(ft),
        "presented_fps": round(len(every) / seconds, 1) if seconds > 0 else None,
        "displayed_fps": displayed,
        "native_fps": native,
        "native_from": native_from,
    })
    return m


def read_samples(path: Path) -> list[dict]:
    with path.open(newline="", encoding="utf-8-sig") as f:
        return list(csv.DictReader(f))


def _floats(rows, key):
    out = []
    for r in rows:
        try:
            v = float(r.get(key) or "nan")
        except ValueError:
            continue
        if math.isfinite(v):
            out.append(v)
    return out


def sample_metrics(rows: list[dict]) -> dict:
    """Peaks over the whole run; utilization over the capture (phase "capture")
    when there was one, else over the whole run."""
    capture = [r for r in rows if r.get("phase") == "capture"] or rows

    def pct(key, p, src=capture):
        v = sorted(_floats(src, key))
        return round(report.percentile(v, p), 1) if v else None

    def peak(key):
        v = _floats(rows, key)
        return round(max(v), 1) if v else None

    return {
        "samples": len(rows),
        "capture_samples": len(capture) if capture is not rows else 0,
        "cpu_percent_p50": pct("cpu_percent", 50),
        "cpu_percent_p95": pct("cpu_percent", 95),
        "gpu_3d_percent_p50": pct("gpu_3d_percent", 50),
        "gpu_3d_percent_p95": pct("gpu_3d_percent", 95),
        "nv_gpu_util_percent_p50": pct("nv_gpu_util_percent", 50),
        "peak_working_set_mb": peak("working_set_mb"),
        "peak_private_mb": peak("private_mb"),
        "peak_gpu_dedicated_mb": peak("gpu_dedicated_mb"),
        "peak_gpu_shared_mb": peak("gpu_shared_mb"),
        "peak_nv_mem_used_mb": peak("nv_mem_used_mb"),
    }


def scrub(value, key: str | None = None):
    """No paths, user, host or e-mail names in a report (analyze.redact)."""
    if isinstance(value, str):
        if key and (key.endswith("sha256") or key == "version"):
            return value
        return analyze.redact(value, redact_ip=False)
    if isinstance(value, dict):
        return {k: scrub(v, k) for k, v in value.items()}
    if isinstance(value, list):
        return [scrub(v, key) for v in value]
    return value


def session(run_dir: Path) -> dict:
    meta_path = run_dir / "meta.json"
    meta = json.loads(meta_path.read_text(encoding="utf-8-sig")) if meta_path.is_file() else {}
    log_path = run_dir / "play.log"
    text = read_log(log_path) if log_path.is_file() else ""
    window = None
    cs, ce = utc(meta.get("capture_start_utc")), utc(meta.get("capture_end_utc"))
    if cs:
        window = (cs, ce)
    parsed = parse_log(text, utc(meta.get("launch_utc")), window)
    pm = None
    pm_path = run_dir / "presentmon.csv"
    if pm_path.is_file():
        rows = report.read_csv(pm_path)
        try:
            pm = presentmon_metrics(rows, parsed["frame_generation"]["generated_each"])
        except ValueError as e:
            pm = {"error": str(e)}
    samples = None
    s_path = run_dir / "samples.csv"
    if s_path.is_file():
        rows = read_samples(s_path)
        samples = sample_metrics(rows) if rows else None
    exit_info = parsed["exit"]
    exit_info["process_exit_code"] = meta.get("exit_code")
    exit_info["stopped_by_script"] = bool(meta.get("stopped_by_script"))
    exit_info["zip_logs"] = meta.get("zip_logs")
    result = {
        "schema": SCHEMA,
        "label": meta.get("label") or run_dir.name,
        "cache": meta.get("cache"),
        "route": meta.get("route"),
        "run_index": meta.get("run_index"),
        "exe_name": meta.get("exe_name"),
        "exe_sha256": meta.get("exe_sha256"),
        "version": meta.get("version"),
        "settings": report.public_env(meta.get("env")),
        "system": system_lines(text),
        "log_lines": text.count("\n"),
        **parsed,
        "presentmon": pm,
        "samples": samples,
    }
    result["exit"] = exit_info
    return scrub(result)


def _fmt(v):
    if v is None:
        return "-"
    if isinstance(v, float):
        return f"{v:.2f}".rstrip("0").rstrip(".")
    return str(v)


def session_markdown(s: dict) -> str:
    pm = s.get("presentmon") or {}
    lf = s.get("log_frames") or {}
    sm = s.get("samples") or {}
    st = s["startup"]
    pl = s["pipelines"]
    au = s.get("audio") or {}
    fg = s["frame_generation"]
    rows = [
        ("Time to menu input (s)", st["menu_input_s"]),
        ("Time to world render setup (s)", st["render_phases_s"]),
        ("Pipelines made without a blob", pl["created_without_blob"]),
        ("Pipelines loaded with a blob", pl["loaded_with_blob"]),
        ("Shader cache misses", pl["shader_cache_misses"]),
        ("Frame generation (generated per title frame)", fg["generated_each"]),
        ("Native FPS (log)", lf.get("native_fps")),
        ("Displayed FPS estimate (log)", lf.get("displayed_fps_estimate")),
        ("Median of 5 s windows' p99 (ms, log)", lf.get("median_window_p99_ms")),
        ("Worst interval (ms, log)", lf.get("worst_ms")),
        ("Rendered FPS (PresentMon)", pm.get("avg_fps")),
        ("Native FPS (PresentMon)", pm.get("native_fps")),
        ("Presented FPS (PresentMon)", pm.get("presented_fps")),
        ("Displayed FPS (PresentMon)", pm.get("displayed_fps")),
        ("p50 / p95 / p99 / p99.9 (ms)", " / ".join(_fmt(pm.get(k)) for k in ("p50_ms", "p95_ms", "p99_ms", "p99_9_ms")) if pm else None),
        ("1% / 0.1% low (FPS)", f"{_fmt(pm.get('low1_fps'))} / {_fmt(pm.get('low01_fps'))}" if pm else None),
        ("Stutters", pm.get("stutters")),
        ("Peak working set / private (MB)", f"{_fmt(sm.get('peak_working_set_mb'))} / {_fmt(sm.get('peak_private_mb'))}" if sm else None),
        ("Peak process commit (MB, log)", s["memory"]["peak_process_commit_mb"]),
        ("Peak VRAM (MB, log / counter)", f"{_fmt(s['memory']['peak_vram_mb'])} / {_fmt(sm.get('peak_gpu_dedicated_mb'))}"),
        ("CPU % p50 (of all cores) / GPU 3D % p50", f"{_fmt(sm.get('cpu_percent_p50'))} / {_fmt(sm.get('gpu_3d_percent_p50'))}" if sm else None),
        ("Audio underruns (XMA, whole run)", au.get("underruns")),
        ("Title exit code", s["exit"]["title_exit_code"]),
        ("Crash / device removed", f"{s['exit']['crash']} / {s['exit']['device_removed']}"),
    ]
    out = [f"# Run: {s['label']} ({s.get('cache') or '?'} cache)", "",
           f"- Build: {s['system'].get('build', '-')}; exe SHA-256 `{s.get('exe_sha256') or '-'}`",
           f"- GPU: {s['system'].get('gpu', '-')}", f"- CPU: {s['system'].get('cpu', '-')}",
           f"- Startup times count from the {st['from'] or '-'}.", "",
           "| metric | value |", "|---|---|"]
    out += [f"| {k} | {_fmt(v)} |" for k, v in rows]
    out += ["", "`-`: not in the log or capture. Native FPS counts the title's own frames; displayed FPS"
            " includes generated frames."]
    return "\n".join(out) + "\n"


# (dotted key, label, better) for compare; better "higher", "lower" or None.
COMPARE_METRICS = (
    ("startup.menu_input_s", "Time to menu input (s)", "lower"),
    ("startup.render_phases_s", "Time to world render setup (s)", "lower"),
    ("pipelines.created_without_blob", "Pipelines made without a blob", "lower"),
    ("pipelines.loaded_with_blob", "Pipelines loaded with a blob", None),
    ("pipelines.shader_cache_misses", "Shader cache misses", "lower"),
    ("presentmon.native_fps", "Native FPS (PresentMon)", "higher"),
    ("presentmon.displayed_fps", "Displayed FPS (PresentMon)", "higher"),
    ("presentmon.p50_ms", "Frame time p50 (ms)", "lower"),
    ("presentmon.p95_ms", "Frame time p95 (ms)", "lower"),
    ("presentmon.p99_ms", "Frame time p99 (ms)", "lower"),
    ("presentmon.p99_9_ms", "Frame time p99.9 (ms)", "lower"),
    ("presentmon.low1_fps", "1% low (FPS)", "higher"),
    ("presentmon.low01_fps", "0.1% low (FPS)", "higher"),
    ("presentmon.stutters", "Stutters", "lower"),
    ("presentmon.spikes_over_50ms", "Frames over 50 ms", "lower"),
    ("log_frames.native_fps", "Native FPS (log)", "higher"),
    ("log_frames.median_window_p99_ms", "Median 5 s window p99 (ms, log)", "lower"),
    ("log_frames.worst_ms", "Worst interval (ms, log)", "lower"),
    ("samples.cpu_percent_p50", "CPU % p50 (of all cores)", None),
    ("samples.gpu_3d_percent_p50", "GPU 3D % p50", None),
    ("samples.peak_working_set_mb", "Peak working set (MB)", "lower"),
    ("samples.peak_private_mb", "Peak private bytes (MB)", "lower"),
    ("memory.peak_process_commit_mb", "Peak process commit (MB, log)", "lower"),
    ("memory.peak_vram_mb", "Peak VRAM (MB, log)", "lower"),
    ("samples.peak_gpu_dedicated_mb", "Peak VRAM (MB, counter)", "lower"),
    ("audio.underruns", "Audio underruns (XMA)", "lower"),
)


def dig(d: dict, dotted: str):
    for part in dotted.split("."):
        if not isinstance(d, dict):
            return None
        d = d.get(part)
    return d if isinstance(d, (int, float)) and not isinstance(d, bool) else None


def compare(sessions: list[dict]) -> dict:
    groups: dict[str, list[dict]] = {}
    for s in sessions:
        groups.setdefault(f"{s['label']} ({s.get('cache') or '?'})", []).append(s)
    names = list(groups)
    table = []
    for key, label, better in COMPARE_METRICS:
        row = {"metric": label, "key": key, "better": better, "groups": {}}
        for name in names:
            values = [v for v in (dig(s, key) for s in groups[name]) if v is not None]
            row["groups"][name] = None if not values else {
                "median": round(statistics.median(values), 2),
                "min": round(min(values), 2),
                "max": round(max(values), 2),
                "n": len(values),
            }
        if all(g is None for g in row["groups"].values()):
            continue
        base = row["groups"][names[0]]
        for name in names[1:]:
            g = row["groups"][name]
            if g and base and base["median"]:
                g["change_percent"] = round(100 * (g["median"] - base["median"]) / base["median"], 1)
        table.append(row)
    return {
        "schema": COMPARE_SCHEMA,
        "groups": {n: {"runs": len(g), "comparable": len(g) >= 3,
                       "exe_sha256": sorted({s.get("exe_sha256") or "-" for s in g}),
                       "run_order": [s.get("run_index") for s in g]} for n, g in groups.items()},
        "crashes": {n: sum(1 for s in g if s["exit"]["crash"] or s["exit"]["device_removed"]) for n, g in groups.items()},
        "metrics": table,
    }


def compare_markdown(c: dict) -> str:
    names = list(c["groups"])
    out = ["# Comparison (medians, min-max in brackets)", ""]
    for n, g in c["groups"].items():
        note = "" if g["comparable"] else " - fewer than 3 runs: not comparable"
        out.append(f"- **{n}**: {g['runs']} runs, {c['crashes'][n]} crashed{note}")
    out += ["", "| metric | " + " | ".join(names) + " |", "|---" * (len(names) + 1) + "|"]
    for row in c["metrics"]:
        cells = []
        for i, n in enumerate(names):
            g = row["groups"][n]
            if g is None:
                cells.append("-")
                continue
            cell = f"{_fmt(g['median'])} ({_fmt(g['min'])}-{_fmt(g['max'])})"
            if i and "change_percent" in g:
                cell += f" {g['change_percent']:+.1f}%"
            cells.append(cell)
        arrow = {"higher": " (higher is better)", "lower": " (lower is better)"}.get(row["better"], "")
        out.append(f"| {row['metric']}{arrow} | " + " | ".join(cells) + " |")
    out += ["", "Changes are against the first column. A difference inside both columns' min-max ranges is noise until more runs say otherwise."]
    return "\n".join(out) + "\n"


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    se = sub.add_parser("session", help="write session.json and session.md for one dev.ps1 run folder")
    se.add_argument("run_dir", type=Path)
    co = sub.add_parser("compare", help="compare run folders (each needs a session.json, made if missing)")
    co.add_argument("run_dirs", type=Path, nargs="+")
    co.add_argument("--out", type=Path, help="folder for compare.json and compare.md (default: the first run's parent)")
    a = ap.parse_args(argv)
    if a.cmd == "session":
        s = session(a.run_dir)
        (a.run_dir / "session.json").write_text(json.dumps(s, indent=2) + "\n", encoding="utf-8")
        md = session_markdown(s)
        (a.run_dir / "session.md").write_text(md, encoding="utf-8")
        print(md)
        return 0
    sessions = []
    for d in a.run_dirs:
        path = d / "session.json"
        if not path.is_file():
            s = session(d)
            path.write_text(json.dumps(s, indent=2) + "\n", encoding="utf-8")
        sessions.append(json.loads(path.read_text(encoding="utf-8")))
    c = compare(sessions)
    out = a.out or a.run_dirs[0].parent
    out.mkdir(parents=True, exist_ok=True)
    (out / "compare.json").write_text(json.dumps(c, indent=2) + "\n", encoding="utf-8")
    md = compare_markdown(c)
    (out / "compare.md").write_text(md, encoding="utf-8")
    print(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())
