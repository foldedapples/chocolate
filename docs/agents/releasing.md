# Releasing and branches (`foldedapples/chocolate`)

Read this when an update is finished. Every completed update is committed, pushed to `main` and
published as one new alpha. `docs/RELEASING.md` has the same build by hand on a Windows PC.

## Before the release: bring GitHub up to date

1. Look at the local checkout (`git status`, `git log origin/main..HEAD`, `git branch -a`),
   `origin/main`, open pull requests (`gh pr list`), tags and Releases (`gh release list`).
2. Find finished work that is only local or on another branch. Leave unrelated work alone.
3. Bring it onto `main` through a pull request from the task's branch: push the branch, open
   the PR, wait for CI (the four `CI` jobs are required), merge it. No direct push to `main`,
   no force-push. Check `origin/main` holds the work.

## One alpha per update

1. **Version.** Take the highest `v0.1.0-alpha.N` tag (`git ls-remote --tags origin`) and use the
   next unused number. A tag that exists without a Release: inspect it, and reuse it only if it
   points at the exact commit being released. **Never move or delete an existing tag.**
2. **Show the version everywhere:** `apps/chocolate/Cargo.toml` (`chocolate --version`, the log
   and the window title come from it), `Cargo.lock` (`cargo update -p chocolate --offline` or a
   build), `README.md`, `docs/RELEASING.md`'s examples. Chocolate Menu's own revision (`0.6` in
   `crates/larp-hle/src/trainer/`) is separate and changes only when the menu does.
3. **`CHANGELOG.md`:** a `## v0.1.0-alpha.N` section at the top with what changed for players
   since the last *published* release, and a "Not verified yet" list of every gameplay check
   that has not been run. The section is the release's notes, word for word.
4. **Merge the PR into `main`.** The `Release` workflow (`.github/workflows/release.yml`) sees a
   version without a Release and, on GitHub's Windows machine, from that exact commit: runs the
   workspace's tests, fetches the Agility runtime from NuGet (hash pinned), runs
   `tools\package\package.ps1`, checks that `BUILD.txt` and `chocolate.exe --version` in the zip
   name the commit and version, writes the SHA-256, tags the commit, and publishes a GitHub
   **prerelease** with the FULL zip, its `.sha256` and the changelog section; then downloads the
   published zip and compares its hash. A push whose version is already released publishes
   nothing.
5. **Verify** as someone signed out would: the Release page opens, the zip downloads, its
   SHA-256 is the one in the notes, the tag is the commit on `main`
   (`gh api repos/foldedapples/chocolate/commits/v0.1.0-alpha.N -q .sha`).
6. **Report** the `main` commit, the version, the Release link and the zip's direct link:
   `https://github.com/foldedapples/chocolate/releases/download/v0.1.0-alpha.N/chocolate-v0.1.0-alpha.N-windows-x64-FULL.zip`.
   If a step is blocked, say which one and what was uploaded.

If the workflow fails, nothing was tagged or published unless its last two steps ran: fix it in a
new PR with the same version. Once a tag exists at another commit, use the next number.
Check the failed job's log and fix the cause before retrying. A successful push alone does not
finish a release. Wait for the Release workflow and verify the public assets before reporting it.

Releases are prereleases while builds are experimental, so GitHub's `/releases/latest` does not
point at them; link the Releases page or the tag.

## Branches

- Build releases only from `main`. `main` is protected: a pull request, the `CI` checks, no
  force-push, no deletion. The rule set is kept in `.github/rulesets/protect-main.json`
  (Settings > Rules > Rulesets > Import a ruleset, or `gh api -X POST
  repos/foldedapples/chocolate/rulesets --input .github/rulesets/protect-main.json`). The owner is the only maintainer, so no approving review is required;
  the owner (or an agent acting with the owner's access) merges once CI is green.
- Do not keep a second branch in sync with `main` for releases or routine updates.
- Use at most one short-lived branch per task. Reuse it for follow-up fixes. Delete it after
  confirming its changes are on `main` (compare trees or `git cherry`, since a squash merge
  changes the commits) and it has no open pull request.
- Keep historical or unmerged branches until their purpose is clear; ask before deleting one you
  did not make.
- A batch that changes nothing a player gets (docs, CI, these rules) may ride with the next
  alpha instead of having its own: without a version bump the Release workflow publishes nothing.
- Known branches: `old-main-cnf-base` (the CNF-based `main` that alpha.1 to alpha.4 were built
  from, and where those tags live; history only, keep), `perf/fps-pacing` (pull request 1,
  unmerged and unmeasured; keep until it is measured, then merge or close).
