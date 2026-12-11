#!/usr/bin/env python3
"""Blocks clippy and rustfmt findings on the lines a pull request adds or changes.

`main` is not rustfmt-clean and has clippy warnings, so a whole-workspace gate
would fail every PR for code it never touched. This reads the PR's diff
(`git diff -U0 <base>...HEAD`), clippy's JSON messages and `cargo fmt --check`
output, and fails only on findings that sit on added or changed lines; the
rest is counted as already on `main`.

    python tools/ci/changed_lines.py --base <sha> --clippy clippy.json --fmt fmt.txt

Clippy errors (code that does not compile) always fail. Stdlib only.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from dataclasses import dataclass

HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")
# `Diff in <path>:<line>:` (rustfmt 1.8) or `Diff in <path> at line <line>:` (older).
FMT_DIFF = re.compile(r"^Diff in (.+?)(?: at line |:)(\d+):\s*$")
ANSI = re.compile(r"\x1b\[[0-9;]*m")


@dataclass(frozen=True)
class Finding:
    tool: str
    path: str
    lines: tuple[int, ...]
    message: str
    error: bool = False


ROOT = ""


def norm(path: str, root: str | None = None) -> str:
    """Repository-relative path with forward slashes. rustfmt on Windows prints
    absolute `\\\\?\\C:\\...` paths, clippy relative ones with backslashes."""
    root = (ROOT if root is None else root).replace("\\", "/").rstrip("/")
    p = path.replace("\\", "/")
    if p.startswith("//?/"):
        p = p[4:]
    if root and p.lower().startswith(root.lower() + "/"):
        p = p[len(root) + 1 :]
    while p.startswith("./"):
        p = p[2:]
    return p


def changed_lines(diff: str) -> dict[str, set[int]]:
    """Added or changed line numbers (new side) per file, from `git diff -U0`."""
    out: dict[str, set[int]] = {}
    current: str | None = None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            target = line[4:].strip()
            current = None if target == "/dev/null" else norm(target[2:] if target.startswith("b/") else target)
            continue
        m = HUNK.match(line)
        if m and current is not None:
            start = int(m.group(1))
            count = 1 if m.group(2) is None else int(m.group(2))
            out.setdefault(current, set()).update(range(start, start + count))
    return out


def clippy_findings(text: str) -> list[Finding]:
    """Warnings and errors from `cargo clippy --message-format=json`, each once."""
    seen: set[tuple] = set()
    found: list[Finding] = []
    for raw in text.splitlines():
        raw = raw.strip()
        if not raw.startswith("{"):
            continue
        try:
            msg = json.loads(raw)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        m = msg.get("message") or {}
        level = m.get("level")
        if level not in ("warning", "error"):
            continue
        spans = [s for s in m.get("spans") or [] if s.get("is_primary")]
        if not spans:
            if level == "error":
                found.append(Finding("clippy", "", (), m.get("message", ""), True))
            continue
        s = spans[0]
        path = norm(s.get("file_name", ""))
        lines = tuple(range(int(s.get("line_start", 0)), int(s.get("line_end", 0)) + 1))
        key = (path, lines, m.get("message"))
        if key in seen:
            continue
        seen.add(key)
        found.append(Finding("clippy", path, lines, m.get("message", ""), level == "error"))
    return found


def fmt_findings(text: str) -> list[Finding]:
    """Hunks from `cargo fmt --all -- --check`: the current file's lines each
    hunk would change (its `-` lines; a pure insertion counts its anchor line)."""
    found: list[Finding] = []
    path: str | None = None
    line = 0
    removed: list[int] = []
    start = 0

    def close() -> None:
        if path is not None:
            found.append(Finding("rustfmt", path, tuple(removed) or (start,), "not rustfmt-formatted"))

    for raw in text.splitlines():
        raw = ANSI.sub("", raw)
        m = FMT_DIFF.match(raw)
        if m:
            close()
            path, start = norm(m.group(1)), int(m.group(2))
            line, removed = start, []
            continue
        if path is None:
            continue
        if raw.startswith("-"):
            removed.append(line)
            line += 1
        elif raw.startswith(" "):
            line += 1
    close()
    return found


def split(findings: list[Finding], changed: dict[str, set[int]]) -> tuple[list[Finding], list[Finding]]:
    """(blocking, already on main): blocking when on a changed line, and every
    error wherever it points (main builds clean, so an error is the PR's, e.g.
    an unchanged caller of a changed signature)."""
    blocking, existing = [], []
    for f in findings:
        lines = changed.get(f.path, set())
        if f.error or any(n in lines for n in f.lines):
            blocking.append(f)
        else:
            existing.append(f)
    return blocking, existing


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--base", required=True, help="the PR's base commit")
    ap.add_argument("--clippy", help="file with clippy's JSON messages")
    ap.add_argument("--fmt", help="file with `cargo fmt --all -- --check` output")
    args = ap.parse_args(argv)

    global ROOT
    ROOT = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], check=True, capture_output=True, text=True
    ).stdout.strip()

    diff = subprocess.run(
        ["git", "diff", "-U0", "--no-color", f"{args.base}...HEAD", "--", "*.rs"],
        check=True, capture_output=True, text=True, encoding="utf-8",
    ).stdout
    changed = changed_lines(diff)

    findings: list[Finding] = []
    if args.clippy:
        findings += clippy_findings(open(args.clippy, encoding="utf-8", errors="replace").read())
    if args.fmt:
        findings += fmt_findings(open(args.fmt, encoding="utf-8", errors="replace").read())

    blocking, existing = split(findings, changed)
    for f in blocking:
        where = f"file={f.path},line={f.lines[0]}," if f.path else ""
        print(f"::error {where}title={f.tool}::{f.message}")
    by_tool = {t: sum(1 for f in existing if f.tool == t) for t in ("clippy", "rustfmt")}
    print(
        f"{len(changed)} changed .rs files; {len(blocking)} finding(s) on changed lines; "
        f"already on main, not blocking: clippy {by_tool['clippy']}, rustfmt {by_tool['rustfmt']}"
    )
    return 1 if blocking else 0


if __name__ == "__main__":
    sys.exit(main())
