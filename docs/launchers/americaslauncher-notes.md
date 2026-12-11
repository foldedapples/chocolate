# AmericasLauncher: notes for an upstream contribution

These are draft notes. Nothing has been filed yet, and Chocolate has no official integration with AmericasLauncher. The two items below are the issue text drafted for `isaac-btw/AmericasLauncher`, checked against its commit `ddb2c46`.

A patch could not be built here, because no .NET 8 SDK is installed. Ask the owner before filing anything in that repository.

### Custom Runner update check compares against the remote default branch, not the runner's branch or pin

Checked at `ddb2c46` (`src/AmericasLauncher/Services/RunnerService.cs`).

`CheckUpdateAsync` (≈ line 212) and `CheckHealthAsync` (≈ line 246) compare the local `HEAD` with `git ls-remote "<GitUrl>" HEAD`. The remote `HEAD` is always the default branch, so:

1. **A runner that sets `Branch`** (cloned with `--branch`, then updated with `reset --hard @{u}`) is compared with the default branch. It reports "update available" whenever that branch differs from the default, even when the runner's own branch has not moved. A real update on its branch is only noticed by chance.
2. **A runner pinned to a commit or tag** (for example `https://github.com/<owner>/<repo>#<sha>`) always differs from the remote `HEAD`, so it shows "update available" forever. If the user accepts, `UpdateSourceAsync` runs `reset --hard @{u}` (or `origin/HEAD`), which silently moves the runner off its pin.

Suggested fix: compare against the ref the runner actually follows.
- With `Branch` set: `git ls-remote "<GitUrl>" "refs/heads/<Branch>"`.
- For a pinned commit or tag: report "up to date" when local `HEAD` equals the pin, and never `reset` past it.
- Otherwise: keep `HEAD`.

### A prebuilt runner type (download a release, verify its SHA-256)

Custom Runners always `git clone` and `cargo build --release`, so every player needs Rust, the Visual Studio Build Tools and (for Chocolate, VODKA and VIctory-Bogdy) a suitable `dxc`. Chocolate publishes Windows builds as GitHub releases: `chocolate-<tag>-windows-x64-FULL.zip`, a matching `.sha256`, and a `BUILD.txt` inside naming the commit.

A runner kind that:
- reads `https://api.github.com/repos/<owner>/<repo>/releases` (prereleases optional);
- downloads the asset ending in `-windows-x64-FULL.zip` and its `.sha256`, and refuses a mismatch;
- extracts it into a new folder and switches over only after extraction succeeds, keeping the previous version for rollback;
- carries over `data\`, `mods\` and `options.ini` (Chocolate's `configure.ps1` already migrates these from an earlier install);
- takes the executable name from the runner entry (`bin\chocolate.exe`) instead of the literal `larp.exe`;

would let players install without a toolchain. I can test a patch for this once I have the .NET 8 SDK available.
