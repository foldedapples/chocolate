# Testing: details for AGENTS.md

## Tests never flake

- Assert on the typed values a log line or report is built from, not on text
  captured from a shared logger: another test, or the first use of a
  process-wide resource, can log into the capture window.
- No timing-dependent assertions (sleeps, "finished within N ms").
- Tests that read process-wide counters or state either take one shared lock,
  or run alone in their own process (re-run the test binary for that test).
- Prefer existence checks when order doesn't matter, and pre-filter to the
  relevant items when order matters but the full list doesn't.
- Show the test failing against the old code before the fix (a RED run).

## Never gate on an exit code alone

A test binary that stops mid-run can still exit 0, for example under Wine
when a shared prefix's `wineserver` is killed by another run. Check that every
test binary printed its libtest `test result:` line. Running tests under Wine:
give each run its own prefix.

## Checks and toolchains

`CONTRIBUTING.md` lists the commands every PR runs. In CI, `Windows Build & Tests` runs the
workspace tests, the PR #376 blob-scoping test, the diagnostics check and the release build;
the other jobs check LF line endings, binaries, locales, shell scripts and the Wine tests.
Formatting and clippy run as their own job (`Format & Clippy (changed lines)`). `main` is not
rustfmt-clean (thousands of differences) and has clippy warnings, so the job blocks only findings
on lines the PR adds or changes; what is already on `main` is reported, not blocking. Clearing
that backlog is separate work, one crate per PR, never inside a functional change.

The toolchain is the one `rust-toolchain.toml` pins. Report the exact `rustc -V` of every
toolchain you ran; a GNU run without MinGW set up as `CONTRIBUTING.md` describes is not a GNU run.

## Validation levels

Not tested · Static analysis · Unit-tested · Integration-tested · Synthetic benchmark ·
Hardware-tested · In-game tested · Extended gameplay tested.

A PR names the highest level reached and nothing above it. Synthetic benchmarks measure a
mechanism (a lock, a decoder, a limiter), not gameplay; their PR says so.

A hardware or in-game run records: CPU, GPU and driver version, OS build, RAM and VRAM,
Chocolate version and commit (`chocolate.exe --version`), profile (`series-s` / `series-x`),
graphics settings and resolution, shader cache state (cold / warm), duration, and the results
(`tools/bench`, `tools/frame-report`). No account names, serial numbers or paths with a user name.
NVIDIA, AMD, Intel and Linux are each unverified until run on that hardware.
