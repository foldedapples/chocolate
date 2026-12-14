# Releasing and branches (`foldedapples/chocolate`)

Read this when an update is finished. Every completed update lands on `main` (through its pull
request) and is published as one new version: a prerelease until it has been played, a release
marked Latest once it has. `docs/RELEASING.md` has the same build by hand on a Windows PC.

## Before the release: bring GitHub up to date

1. Look at the local checkout (`git status`, `git log origin/main..HEAD`, `git branch -a`),
   `origin/main`, open pull requests (`gh pr list`), tags and Releases (`gh release list`).
2. Find finished work that is only local or on another branch. Leave unrelated work alone.
3. Commit it on `main` and push `main` (a plain fast-forward push; if `origin/main` moved,
   `git pull --rebase` local unpushed commits first, never force-push). Check `origin/main` is
   that commit.

## One version per update

1. **Version.** Take the highest tag (`git ls-remote --tags origin`) and use the next unused
   version. A build not yet played is a prerelease, `X.Y.Z-alpha.N` (or `-beta.N`, `-rc.N`); a
   build played on Windows NVIDIA from that commit's code is a release, `X.Y.Z` (the first is
   `0.1.0`; then the minor number for new features, the patch number for fixes only). The
   Release workflow takes the kind from the version. A release is always the highest version so
   far: the workflow marks it Latest. A tag that exists without a Release: inspect it, and reuse it only if it
   points at the exact commit being released. **Never move or delete an existing tag.**
2. **Show the version everywhere:** `apps/chocolate/Cargo.toml` (`chocolate --version`, the log
   and the window title come from it), `Cargo.lock` (`cargo update -p chocolate --offline` or a
   build), `README.md`, `docs/RELEASING.md`'s examples. Chocolate Menu's own revision (`0.6` in
   `crates/larp-hle/src/trainer/`) is separate and changes only when the menu does.
3. **`CHANGELOG.md`:** a `## vX.Y.Z…` section at the top with what changed for players since the
   last *published* release. A prerelease has a "Not verified yet" list of every gameplay check
   that has not been run. A release must have `### Installing and updating`, `### Shader cache`
   (whether the update rebuilds the translated-shader cache or the pipelines, and what that
   costs at first start) and `### Known issues` (including the hardware and systems not run);
   the workflow refuses a release without them. The section is the notes, word for word. Never
   state a speed or memory gain that was not measured in the game, and say how it was measured.
4. **Push `main`.** The `Release` workflow (`.github/workflows/release.yml`) sees a
   version without a Release and, on GitHub's Windows machine, from that exact commit: runs the
   workspace's tests, fetches the Agility runtime from NuGet (hash pinned), runs
   `tools\package\package.ps1`, checks that `BUILD.txt` and `chocolate.exe --version` in the zip
   name the commit and version, writes the SHA-256, tags the commit, and publishes a GitHub
   **prerelease** (marked not Latest), or a **release marked Latest** for a plain `X.Y.Z`, with the
   FULL zip, its `.sha256` and the changelog section; then downloads the published zip and
   compares its hash, and for a release checks that `/releases/latest` is the new tag. A push whose version is already released publishes
   nothing.
5. **Verify** as someone signed out would: the Release page opens, the zip downloads, its
   SHA-256 is the one in the notes, the tag is the commit on `main`
   (`gh api repos/foldedapples/chocolate/commits/v0.1.0-alpha.N -q .sha`).
6. **Report** the `main` commit, the version, the Release link and the zip's direct link:
   `https://github.com/foldedapples/chocolate/releases/download/v0.1.0-alpha.N/chocolate-v0.1.0-alpha.N-windows-x64-FULL.zip`.
   If a step is blocked, say which one and what was uploaded.

If the workflow fails, nothing was tagged or published unless its last two steps ran: fix it on `main`
and push again with the same version. Once a tag exists at another commit, use the next number.
Check the failed job's log and fix the cause before retrying. A successful push alone does not
finish a release. Wait for the Release workflow and verify the public assets before reporting it.

GitHub's `/releases/latest` (and the "Latest" badge) is the newest release, never a prerelease:
link it for players. A prerelease is linked by its tag.

## Channels

| Channel | What it is | Made by | Needs |
|---|---|---|---|
| **Nightly** | The FULL zip of `main`'s head, as a 14-day workflow artifact with its SHA-256 and a build provenance attestation; no tag, no Release | `.github/workflows/nightly.yml` (daily when `main` moved, or by hand) | green tests |
| **Prerelease** | `vX.Y.Z-alpha.N` (or `-beta.N`, `-rc.N`), a GitHub prerelease, never Latest | `.github/workflows/release.yml` on a version bump | green CI; a "Not verified yet" list in its notes |
| **Release** | `vX.Y.Z`, a GitHub release marked **Latest** | `.github/workflows/release.yml` on a version bump | the build played on Windows NVIDIA from that commit's code (story start, a city drive, combat, the menu, a save and load) with no crash or visual regression against the previous release; any speed or memory claim measured with the bench procedure (`docs/BENCHMARKING.md`); `Installing and updating`, `Shader cache` and `Known issues` in its notes, the last naming Windows AMD and Linux/Proton where they were not run |

A build becomes a Release only on evidence from the game. Unit tests, synthetic benchmarks and a
green CI make a prerelease, never a Release. A prerelease that was then played is released by
bumping the version to the plain `X.Y.Z` with no other code change, so the Release is the build
that was played. Every published build keeps its `BUILD.txt` (commit), SHA-256 and,
for nightlies, a provenance attestation (`gh attestation verify <zip> -R foldedapples/chocolate`).

## Automated checks

- **CI** (`ci.yml`, every push and PR): hygiene (LF scripts, locale JSON, no binaries, Trojan-Source
  and dropper patterns), the Linux scripts' tests, the Windows build and workspace tests (with the
  diagnostics feature), and the Wine test run.
- **Dependency audit** (`audit.yml`): `cargo audit` against RustSec on any `Cargo.lock`/`Cargo.toml`
  change and weekly; a known vulnerability fails it.
- **Package integrity**: the Release and Nightly workflows check that the zip's `BUILD.txt` and
  `chocolate.exe --version` name the commit, and the Release workflow re-downloads the published zip and
  compares its hash.

## Branches

- Build releases only from `main`. `main` blocks force-push and deletion; the rule set is kept in
  `.github/rulesets/protect-main.json` (Settings > Rules > Rulesets > Import a ruleset). CI runs on
  every push; a red CI is fixed on `main` at once.
- Do not keep a second branch in sync with `main` for releases or routine updates.
- Significant changes (runtime behaviour: GPU, shaders, audio, pacing, memory, the menu's game
  hooks) go on a topic branch (`gpu/…`, `audio/…`, `pacing/…`, `menu/…`) with a pull request, one
  focused change each; merge after green CI and, where AGENTS.md §3 asks, runtime evidence. Docs,
  locales and CI fixes also go through a (small) pull request: the `Protect main` ruleset
  (`.github/rulesets/protect-main.json`) requires one and the required checks. Delete a branch once it is merged (compare trees
  or `git cherry`, since a squash merge changes the commits) and has no open pull request.
- `experimental/*` branches (such as `experimental/vodka-next`) are never merged into `main`
  without the runtime validation their own notes list.
- Keep historical or unmerged branches until their purpose is clear; ask before deleting one you
  did not make.
- A batch that changes nothing a player gets (docs, CI, these rules) may ride with the next
  alpha instead of having its own: without a version bump the Release workflow publishes nothing.
- Known branches: `old-main-cnf-base` (the CNF-based `main` that alpha.1 to alpha.4 were built
  from, and where those tags live; history only, keep), `perf/fps-pacing` (pull request 1,
  unmerged and unmeasured; keep until it is measured, then merge or close).
