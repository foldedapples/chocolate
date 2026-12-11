"""Tests for changed_lines.py: python -m unittest discover -s tools/ci -p "test_*.py"."""

import json
import unittest

import changed_lines as cl

ROOT = "C:/src/chocolate"

DIFF = """\
diff --git a/crates/larp-hle/src/a.rs b/crates/larp-hle/src/a.rs
index 1111111..2222222 100644
--- a/crates/larp-hle/src/a.rs
+++ b/crates/larp-hle/src/a.rs
@@ -10,0 +11,3 @@ fn f() {
+    let x = 1;
+    let y = 2;
+    let z = 3;
@@ -40 +43 @@ fn g() {
-    old();
+    new();
@@ -60,2 +62,0 @@ fn h() {
-    gone();
-    gone_too();
diff --git a/apps/chocolate/src/new.rs b/apps/chocolate/src/new.rs
new file mode 100644
--- /dev/null
+++ b/apps/chocolate/src/new.rs
@@ -0,0 +1,2 @@
+pub fn new() {}
+
diff --git a/crates/larp-gpu/src/gone.rs b/crates/larp-gpu/src/gone.rs
deleted file mode 100644
--- a/crates/larp-gpu/src/gone.rs
+++ /dev/null
@@ -1 +0,0 @@
-fn gone() {}
"""

# As `cargo fmt --all -- --check` prints it on Windows (rustfmt 1.8), colours included.
FMT = (
    "Diff in \\\\?\\C:\\src\\chocolate\\crates\\larp-hle\\src\\a.rs:41:\n"
    "     fn g() {\n"
    "         let a = 0;\n"
    "\x1b[31m-    new();\n"
    "\x1b[0m\x1b[32m+    new( );\n"
    "\x1b[0m"
    "Diff in \\\\?\\C:\\src\\chocolate\\crates\\larp-hle\\src\\a.rs:100:\n"
    "\x1b[31m-fn far()  {}\n"
    "\x1b[0m\x1b[32m+fn far() {}\n"
    "\x1b[0m"
    "Diff in /home/ci/chocolate/apps/chocolate/src/other.rs at line 5:\n"
    "-a\n"
    "+b\n"
)


def clippy(path, line_start, line_end=None, level="warning", text="needless borrow"):
    return json.dumps(
        {
            "reason": "compiler-message",
            "message": {
                "level": level,
                "message": text,
                "spans": [
                    {"file_name": path, "line_start": line_start, "line_end": line_end or line_start, "is_primary": True}
                ],
            },
        }
    )


class ChangedLines(unittest.TestCase):
    def setUp(self):
        cl.ROOT = ROOT

    def test_added_and_changed_lines_per_file(self):
        changed = cl.changed_lines(DIFF)
        self.assertEqual(changed["crates/larp-hle/src/a.rs"], {11, 12, 13, 43})
        self.assertEqual(changed["apps/chocolate/src/new.rs"], {1, 2})

    def test_a_deletion_adds_no_lines_and_a_deleted_file_is_absent(self):
        changed = cl.changed_lines(DIFF)
        self.assertNotIn(62, changed["crates/larp-hle/src/a.rs"])
        self.assertNotIn("crates/larp-gpu/src/gone.rs", changed)

    def test_paths_are_made_relative_to_the_repository(self):
        self.assertEqual(cl.norm("\\\\?\\C:\\src\\chocolate\\crates\\x.rs", ROOT), "crates/x.rs")
        self.assertEqual(cl.norm("c:/SRC/chocolate/crates/x.rs", ROOT), "crates/x.rs")
        self.assertEqual(cl.norm("crates\\larp-gpu\\src\\y.rs", ROOT), "crates/larp-gpu/src/y.rs")
        self.assertEqual(cl.norm("./apps/z.rs", ROOT), "apps/z.rs")

    def test_rustfmt_hunks_cover_the_lines_they_would_change(self):
        found = cl.fmt_findings(FMT)
        self.assertEqual([(f.path, f.lines) for f in found][:2], [
            ("crates/larp-hle/src/a.rs", (43,)),
            ("crates/larp-hle/src/a.rs", (100,)),
        ])
        self.assertEqual(found[2].lines, (5,))

    def test_clippy_messages_are_read_once_each(self):
        text = "\n".join([
            clippy("crates\\larp-hle\\src\\a.rs", 12),
            clippy("crates\\larp-hle\\src\\a.rs", 12),  # the same warning from a second target
            '{"reason":"compiler-artifact"}',
            "not json",
        ])
        found = cl.clippy_findings(text)
        self.assertEqual(len(found), 1)
        self.assertEqual((found[0].path, found[0].lines), ("crates/larp-hle/src/a.rs", (12,)))

    def test_only_findings_on_changed_lines_block(self):
        changed = cl.changed_lines(DIFF)
        findings = cl.clippy_findings("\n".join([
            clippy("crates\\larp-hle\\src\\a.rs", 12),          # added line
            clippy("crates\\larp-hle\\src\\a.rs", 30),          # untouched line in a changed file
            clippy("crates\\larp-gpu\\src\\c.rs", 12),          # untouched file
            clippy("crates\\larp-hle\\src\\a.rs", 41, 44),      # span reaching a changed line
        ])) + cl.fmt_findings(FMT)
        blocking, existing = cl.split(findings, changed)
        self.assertEqual(
            sorted((f.tool, f.path, f.lines[0]) for f in blocking),
            [("clippy", "crates/larp-hle/src/a.rs", 12), ("clippy", "crates/larp-hle/src/a.rs", 41),
             ("rustfmt", "crates/larp-hle/src/a.rs", 43)],
        )
        self.assertEqual(len(existing), 4)

    def test_an_error_without_a_place_always_blocks(self):
        err = json.dumps({"reason": "compiler-message",
                          "message": {"level": "error", "message": "could not compile", "spans": []}})
        blocking, _ = cl.split(cl.clippy_findings(err), {})
        self.assertEqual(len(blocking), 1)

    def test_an_error_on_an_unchanged_line_blocks(self):
        # A changed signature breaks an untouched caller.
        found = cl.clippy_findings(clippy("crates\\larp-gpu\\src\\c.rs", 7, level="error", text="mismatched types"))
        blocking, existing = cl.split(found, cl.changed_lines(DIFF))
        self.assertEqual((len(blocking), len(existing)), (1, 0))


if __name__ == "__main__":
    unittest.main()
