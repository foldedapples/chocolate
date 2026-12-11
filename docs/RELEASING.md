# Releasing

All commands run in PowerShell from a short-path checkout (for example `C:\src\chocolate`).

1. Build, check and zip. The tree must be clean.

   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\package\package.ps1
   ```

   This writes `dist\chocolate-v<version>-windows-x64-FULL.zip` and its `.sha256`. `BUILD.txt`
   in the zip names the commit, the build id (the commit, `-dirty` for uncommitted changes) and
   the SHA-256 of `bin\chocolate.exe`. The script fails if the exe, or the exe read back out of
   the finished zip, is not that build, so a stale exe (`-SkipBuild` after a new commit) cannot
   be released. Put the zip's SHA-256 and the exe's SHA-256 (the script prints both) in the
   release notes.

2. Test the zip from a clean extraction to a path with spaces: run `configure.cmd`, then
   `series-x.cmd` and `series-s.cmd`. Run configure again, extract the zip again over the
   install, and check that `options.ini`, `data\` and `mods\` are kept.

3. Tag the commit that `BUILD.txt` names, and push it:

   ```powershell
   git tag -a v0.1.0-alpha.6 -m "Chocolate v0.1.0-alpha.6" <commit>
   git push github main v0.1.0-alpha.6
   ```

4. Publish the release with the GitHub CLI (`winget install GitHub.cli`, then
   `gh auth login`). Publish it as a full release marked latest (`--latest`), with
   "(experimental)" in the title while builds are experimental. Do not use `--prerelease`:
   GitHub never makes a prerelease the latest release, so with only prereleases the repository
   page shows a tag count instead of a release, and `/releases/latest` has nothing to give.

   ```powershell
   gh release create v0.1.0-alpha.6 --latest --title "Chocolate v0.1.0-alpha.6 (experimental)" `
     --notes-file docs\releases\v0.1.0-alpha.6.md `
     dist\chocolate-v0.1.0-alpha.6-windows-x64-FULL.zip dist\chocolate-v0.1.0-alpha.6-windows-x64-FULL.zip.sha256
   ```

The direct download URL is then
`https://github.com/foldedapples/chocolate/releases/download/v0.1.0-alpha.6/chocolate-v0.1.0-alpha.6-windows-x64-FULL.zip`,
and `https://github.com/foldedapples/chocolate/releases/latest` always opens the newest release.
