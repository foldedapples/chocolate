#!/usr/bin/env python3
"""Community benchmark reports from a bench.ps1 results folder (opt-in).

    python3 tools/bench/report.py make  <run folder> [--out <folder>]
    python3 tools/bench/report.py check <community-report.json> [--csv <run folder>]

`make` reads a folder bench.ps1 wrote (meta.json, summary.json, runN.csv) and
writes two files next to it, or into --out:

  community-report.json  schema "chocolate-bench/1": the hardware model names,
                         driver, OS build, display mode, the runner, its exe
                         hash, route, preset, LARP_* settings and, per run,
                         the metrics recomputed from that run's PresentMon
                         CSV, with the CSV's SHA-256.
  community-report.md    the same, for people.

Nothing else from meta.json is copied. The report never holds the computer
or user name, a path, the game's files or hashes of them, the command line,
the power plan or the page file. Values of LARP_* variables that look like
paths are left out. The report is written only when someone runs this; it
is never sent anywhere. Sharing it is a separate, deliberate step
(docs/BENCHMARKING.md, "Sharing a result").

`check` validates a report: the schema, value ranges and the metrics'
consistency with each other (p50 <= p95 <= p99 <= max, 1% low <= average,
frames = average FPS x seconds). With --csv and the run's CSVs it recomputes
every metric and compares the CSV hashes: a report that matches is
"verified"; one checked without its CSVs is "self-reported"; one that fails
any check is "rejected", with the reasons. "Verified" means the numbers
follow from those captures, not that the captures are genuine.

Python 3.8+, standard library only.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import re
import sys
from pathlib import Path

SCHEMA = "chocolate-bench/1"
APP_FRAME_TYPES = {"Application", "NotSet", "Unspecified", ""}
RUNNERS = {"chocolate", "cnf-stock", "darner", "larpcity-v1.3.1-rc.4", "vodka-v0.5.4", "vodka-v0.5.5"}
# Metrics recomputed from a CSV and the tolerance a stored value may differ by
# (bench.ps1 rounds to 0.1 or 0.01).
METRICS = {
    "frames_rendered": 0,
    "frames_generated": 0,
    "avg_fps": 0.051,
    "p50_ms": 0.0051,
    "p95_ms": 0.0051,
    "p99_ms": 0.0051,
    "max_ms": 0.0051,
    "low1_fps": 0.051,
    "low01_fps": 0.051,
    "spikes_over_50ms": 0,
}
PATHLIKE = re.compile(r"([A-Za-z]:[\\/])|(^[\\/])|(\\\\)|(/home/)|(/Users/)", re.IGNORECASE)


def percentile(sorted_values: list[float], p: float) -> float:
    """bench.ps1's Get-Percentile: nearest rank."""
    if not sorted_values:
        return math.nan
    i = min(len(sorted_values) - 1, max(0, math.ceil(p / 100 * len(sorted_values)) - 1))
    return sorted_values[i]


def frame_time_column(rows: list[dict]) -> str:
    """PresentMon 2.x: FrameTime (ms); 1.x: MsBetweenPresents."""
    if not rows:
        raise ValueError("the capture has no frames")
    cols = rows[0].keys()
    if "FrameTime" in cols:
        return "FrameTime"
    if "MsBetweenPresents" in cols:
        return "MsBetweenPresents"
    raise ValueError("no frame-time column (FrameTime or MsBetweenPresents)")


def frame_times(rows: list[dict], ft_col: str) -> list[float]:
    """The positive, finite frame times of `rows`, in capture order."""
    ft = []
    for r in rows:
        try:
            v = float(r[ft_col])
        except (TypeError, ValueError):
            continue
        if v > 0 and math.isfinite(v):
            ft.append(v)
    return ft


def app_frame_times(rows: list[dict]) -> tuple[list[float], int]:
    """bench.ps1's split: the frames the application rendered (PresentMon 2.x
    FrameType Application, or every frame of a capture without FrameType),
    in capture order, and the number of other (generated) frames."""
    ft_col = frame_time_column(rows)
    app = rows
    generated = 0
    if "FrameType" in rows[0].keys():
        app = [r for r in rows if (r.get("FrameType") or "") in APP_FRAME_TYPES]
        generated = len(rows) - len(app)
    return frame_times(app, ft_col), generated


def measure_rows(rows: list[dict], spike_ms: float = 50.0) -> dict:
    """bench.ps1's Measure-Capture, for the metrics a report carries."""
    ft, generated = app_frame_times(rows)
    if not ft:
        raise ValueError("the capture has no rendered frame with a frame time")
    total = sum(ft)
    s = sorted(ft)
    desc = s[::-1]
    n1 = max(1, math.floor(len(ft) * 0.01))
    n01 = max(1, math.floor(len(ft) * 0.001))
    return {
        "frames_rendered": len(ft),
        "frames_generated": generated,
        "seconds": round(total / 1000, 1),
        "avg_fps": round(1000 * len(ft) / total, 1),
        "p50_ms": round(percentile(s, 50), 2),
        "p95_ms": round(percentile(s, 95), 2),
        "p99_ms": round(percentile(s, 99), 2),
        "max_ms": round(s[-1], 2),
        "low1_fps": round(1000 / (sum(desc[:n1]) / n1), 1),
        "low01_fps": round(1000 / (sum(desc[:n01]) / n01), 1),
        "spikes_over_50ms": sum(1 for v in ft if v > spike_ms),
    }


def read_csv(path: Path) -> list[dict]:
    with open(path, newline="", encoding="utf-8-sig") as f:
        return list(csv.DictReader(f))


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def _text(v, limit: int = 120) -> str | None:
    if v is None:
        return None
    s = str(v).strip()[:limit]
    return None if PATHLIKE.search(s) else s


def _number(v):
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) else None


def public_system(system: dict) -> dict:
    """The hardware lines a report may hold: model names, sizes, versions."""
    gpus = system.get("gpus") or []
    if isinstance(gpus, dict):
        gpus = [gpus]
    return {
        "cpu": _text(system.get("cpu")),
        "cores": _number(system.get("cores")),
        "threads": _number(system.get("threads")),
        "ram_gb": _number(system.get("ram_gb")),
        "os": _text(system.get("os")),
        "gpus": [
            {
                "name": _text(g.get("name")),
                "driver": _text(g.get("driver")),
                "vram_gb": _number(g.get("vram_gb")),
                "mode": _text(g.get("mode")),
            }
            for g in gpus
            if isinstance(g, dict)
        ],
    }


def public_env(env) -> dict:
    """LARP_* settings only, and none that hold a path."""
    out = {}
    if not isinstance(env, dict):
        return out
    for k, v in sorted(env.items()):
        if not re.fullmatch(r"LARP_[A-Z0-9_]{1,60}", str(k)):
            continue
        t = _text(v, 60)
        if t is not None:
            out[k] = t
    return out


def make(run_dir: Path) -> dict:
    meta = json.loads((run_dir / "meta.json").read_text(encoding="utf-8-sig"))
    csvs = sorted(run_dir.glob("run*.csv"), key=lambda p: int(re.sub(r"\D", "", p.stem) or 0))
    if not csvs:
        raise ValueError(f"no runN.csv in {run_dir}")
    spike = float((meta.get("target") or {}).get("spike_ms") or 50)
    runs = []
    for i, path in enumerate(csvs, 1):
        m = measure_rows(read_csv(path), spike)
        m["run"] = i
        m["csv_sha256"] = sha256(path)
        runs.append(m)
    runner = meta.get("runner")
    report = {
        "schema": SCHEMA,
        "runner": runner if runner in RUNNERS else None,
        "runner_sha256": _text(meta.get("runner_sha256"), 64),
        "route": _text(meta.get("route"), 60),
        "preset": _text(meta.get("preset"), 120),
        "cold_cache": bool(meta.get("cold_cache")),
        "seconds_per_run": _number(meta.get("seconds")),
        "settings": public_env(meta.get("env")),
        "system": public_system(meta.get("system") or {}),
        "runs": runs,
        "summary": summarize(runs),
    }
    return report


def summarize(runs: list[dict]) -> dict:
    def median(key):
        v = sorted(r[key] for r in runs)
        n = len(v)
        return v[n // 2] if n % 2 else round((v[n // 2 - 1] + v[n // 2]) / 2, 2)

    return {
        "runs": len(runs),
        "median_avg_fps": median("avg_fps"),
        "median_p99_ms": median("p99_ms"),
        "median_low1_fps": median("low1_fps"),
        "comparable": len(runs) >= 3,
    }


def markdown(r: dict, verdict: dict | None = None) -> str:
    s = r["system"]
    gpu = "; ".join(f"{g['name']} (driver {g['driver']}, {g['vram_gb']} GB, {g['mode']})" for g in s["gpus"]) or "?"
    lines = [
        f"# Benchmark: {r['runner']} / {r['route']}",
        "",
        f"- CPU: {s['cpu']} ({s['cores']} cores, {s['threads']} threads), RAM {s['ram_gb']} GB",
        f"- GPU: {gpu}",
        f"- OS: {s['os']}",
        f"- Runner exe SHA-256: `{r['runner_sha256']}`",
        f"- Preset: {r['preset'] or '-'}; cache: {'cold' if r['cold_cache'] else 'warm'}",
        f"- Settings: {', '.join(f'{k}={v}' for k, v in r['settings'].items()) or 'defaults'}",
    ]
    if verdict:
        lines.append(f"- Status: **{verdict['status']}**" + (f" ({'; '.join(verdict['problems'])})" if verdict["problems"] else ""))
    lines += [
        "",
        "| run | avg FPS | p50 ms | p95 ms | p99 ms | max ms | 1% low | 0.1% low | >50 ms | rendered | generated |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for x in r["runs"]:
        lines.append(
            f"| {x['run']} | {x['avg_fps']} | {x['p50_ms']} | {x['p95_ms']} | {x['p99_ms']} | {x['max_ms']} | "
            f"{x['low1_fps']} | {x['low01_fps']} | {x['spikes_over_50ms']} | {x['frames_rendered']} | {x['frames_generated']} |"
        )
    m = r["summary"]
    lines += [
        "",
        f"Median of {m['runs']} runs: {m['median_avg_fps']} FPS average, p99 {m['median_p99_ms']} ms, 1% low {m['median_low1_fps']} FPS."
        + ("" if m["comparable"] else " Fewer than 3 runs: not comparable."),
        "",
        "FPS counts rendered frames only; generated frames are listed apart.",
    ]
    return "\n".join(lines) + "\n"


def check(r: dict, csv_dir: Path | None = None) -> dict:
    problems = []

    def need(cond, why):
        if not cond:
            problems.append(why)

    need(r.get("schema") == SCHEMA, f"schema is not {SCHEMA}")
    need(r.get("runner") in RUNNERS, "unknown runner")
    rs = r.get("runner_sha256")
    need(isinstance(rs, str) and re.fullmatch(r"[0-9A-Fa-f]{64}", rs or "") is not None, "runner_sha256 is not a SHA-256")
    runs = r.get("runs")
    need(isinstance(runs, list) and runs, "no runs")
    text = json.dumps(r)
    need(not PATHLIKE.search(text), "holds something that looks like a path")
    for key in ("computer", "power_plan", "pagefile_mb", "runner_exe", "game_exe", "extra_args"):
        need(f'"{key}"' not in text, f"holds {key}")
    for x in runs or []:
        n = x.get("run", "?")
        try:
            need(0 < x["avg_fps"] <= 1000, f"run {n}: average FPS out of range")
            need(0 < x["p50_ms"] <= x["p95_ms"] <= x["p99_ms"] <= x["max_ms"], f"run {n}: percentiles out of order")
            need(x["low01_fps"] <= x["low1_fps"] <= x["avg_fps"] + 0.1, f"run {n}: lows above the average")
            need(x["frames_generated"] >= 0 and x["frames_rendered"] > 0, f"run {n}: frame counts")
            secs = x["frames_rendered"] / x["avg_fps"]
            need(abs(secs - x["seconds"]) <= max(0.2, 0.01 * secs), f"run {n}: frames, FPS and seconds disagree")
            need(1000 / x["max_ms"] <= x["low01_fps"] + 0.1, f"run {n}: 0.1% low above the slowest frame's rate")
        except (KeyError, TypeError, ZeroDivisionError):
            problems.append(f"run {n}: missing or non-numeric metrics")
    verified = False
    if csv_dir is not None and not problems:
        verified = True
        for x in runs:
            path = csv_dir / f"run{x['run']}.csv"
            if not path.is_file():
                problems.append(f"run {x['run']}: no {path.name}")
                continue
            if sha256(path) != x.get("csv_sha256"):
                problems.append(f"run {x['run']}: the CSV's hash differs")
                continue
            again = measure_rows(read_csv(path))
            for k, tol in METRICS.items():
                if abs(again[k] - x[k]) > tol:
                    problems.append(f"run {x['run']}: {k} is {x[k]}, the CSV gives {again[k]}")
    status = "rejected" if problems else ("verified" if verified else "self-reported")
    return {"status": status, "problems": problems}


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    mk = sub.add_parser("make", help="write community-report.json and .md from a bench.ps1 run folder")
    mk.add_argument("run_dir", type=Path)
    mk.add_argument("--out", type=Path)
    ck = sub.add_parser("check", help="validate a community-report.json")
    ck.add_argument("report", type=Path)
    ck.add_argument("--csv", type=Path, help="the run folder with runN.csv, to verify the metrics")
    a = ap.parse_args(argv)
    if a.cmd == "make":
        r = make(a.run_dir)
        out = a.out or a.run_dir
        out.mkdir(parents=True, exist_ok=True)
        v = check(r, a.run_dir)
        (out / "community-report.json").write_text(json.dumps(r, indent=2) + "\n", encoding="utf-8")
        (out / "community-report.md").write_text(markdown(r, v), encoding="utf-8")
        print(f"{v['status']}: {out / 'community-report.json'}")
        for p in v["problems"]:
            print(f"  {p}")
        return 0 if v["status"] != "rejected" else 1
    r = json.loads(a.report.read_text(encoding="utf-8"))
    v = check(r, a.csv)
    print(v["status"])
    for p in v["problems"]:
        print(f"  {p}")
    return 0 if v["status"] != "rejected" else 1


if __name__ == "__main__":
    sys.exit(main())
