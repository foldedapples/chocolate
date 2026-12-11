<#
.SYNOPSIS
  Builds Chocolate, stages and checks the Windows FULL package, writes
  chocolate-v<version>-windows-x64-FULL.zip and its .sha256.

.DESCRIPTION
  Layout (the CNF-Larp FULL layout AmericasLauncher expects, with our exe):
    configure.cmd  series-s.cmd  series-x.cmd  runtimes.cmd  SETUP.txt  BUILD.txt
    LICENSE  NOTICE.md
    bin\chocolate.exe  bin\shader-replace\  bin\configure.ps1  bin\launch.ps1
    bin\options.ps1  bin\options.default.ini
    bin\D3D12\D3D12Core.dll [d3d12SDKLayers.dll]  (-AgilityDir; required)
    [bin\SDL3.dll]                                 (only when -Sdl3)
  data\, mods\, cache\ and options.ini are made by configure.cmd on the
  user's machine and are never in the zip, so re-extracting keeps them.

  The build maps local folders out of the binary (--remap-path-prefix,
  /PDBALTPATH), and the checks refuse a package that still names this
  machine's user folder, a .pdb, or any file outside the layout.

  The exe asks Windows for the Agility SDK runtime 1.620 in bin\D3D12\
  (apps/chocolate/src/agility.rs). Without it the exe falls back to
  Windows' own runtime, on which a buffer view past 4 GiB removes the
  device, so a release package must carry it: -AgilityDir is required and
  its D3D12Core.dll must be version 1.620. -NoAgility builds a test
  package without it, named ...-FULL-noagility.zip so it cannot pass for a
  release.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\package\package.ps1
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\package\package.ps1 -Sdl3 C:\sdl\SDL3.dll -AgilityDir C:\agility\build\native\bin\x64
#>
param(
    # Defaults to apps\chocolate\Cargo.toml's version.
    [string]$Version,
    [string]$OutDir,
    # Cargo's target folder; defaults to CARGO_TARGET_DIR or <repo>\target.
    [string]$TargetDir,
    # Package an exe that was already built with this script's flags.
    [switch]$SkipBuild,
    # Allow uncommitted changes (the BUILD.txt commit is then marked dirty).
    [switch]$AllowDirty,
    # Optional redistributables, bundled only when given.
    [string]$Sdl3,
    # build\native\bin\x64 of the NuGet package Microsoft.Direct3D.D3D12
    # 1.620.x (the version apps/chocolate/src/agility.rs asks for).
    [string]$AgilityDir,
    # Test package without the Agility runtime (not for release).
    [switch]$NoAgility
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$triple = 'x86_64-pc-windows-msvc'
if (-not $OutDir) { $OutDir = Join-Path $repo 'dist' }
if (-not $TargetDir) { $TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' } }
# Absolute, from where the script was started: .NET calls below (zip,
# WriteAllLines) do not follow Push-Location.
$OutDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)
$TargetDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($TargetDir)
foreach ($p in 'AgilityDir', 'Sdl3') {
    $v = Get-Variable -Name $p -ValueOnly
    if ($v) { Set-Variable -Name $p -Value $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($v) }
}
# The build's variables are put back afterwards, so a later cargo build in
# the same window gets neither this build's id nor its flags.
$savedEnv = @{}
foreach ($v in 'CARGO_ENCODED_RUSTFLAGS', 'LARP_COMMIT', 'LARP_BUILD', 'CARGO_TARGET_DIR') {
    $savedEnv[$v] = [System.Environment]::GetEnvironmentVariable($v, 'Process')
}

function Fail([string]$Why) { Write-Host "PACKAGE CHECK FAILED: $Why" -ForegroundColor Red; exit 1 }
# The last line an exe prints for --version, through Process: under 'Stop',
# PowerShell 5.1 turns a redirected stderr line into a terminating error,
# and chocolate.exe notes a D3D12 runtime fallback on stderr.
function Get-ExeVersion([string]$Exe) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = '--version'
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($info)
    $err = $p.StandardError.ReadToEndAsync()
    $out = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    [void]$err.Result
    $lines = @($out -split "`r?`n" | Where-Object { $_.Trim() })
    if ($lines.Count -eq 0) { return '' }
    return $lines[-1].Trim()
}

function Step([string]$What) { Write-Host "== $What" -ForegroundColor Cyan }

Push-Location $repo
try {
    if (-not $Version) {
        $line = Select-String -Path 'apps\chocolate\Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
        if (-not $line) { Fail 'no version in apps\chocolate\Cargo.toml' }
        $Version = $line.Matches[0].Groups[1].Value
    }
    $commit = (git rev-parse HEAD).Trim()
    $dirty = [bool](git status --porcelain --untracked-files=no)
    if ($dirty -and -not $AllowDirty) { Fail 'uncommitted changes; commit them or pass -AllowDirty' }
    $name = "chocolate-v$Version-windows-x64-FULL"
    # The Agility runtime the exe asks for, checked before anything is built.
    if ($NoAgility) {
        if ($AgilityDir) { Fail '-NoAgility and -AgilityDir together' }
        $name += '-noagility'
        Write-Host 'WARNING: -NoAgility: a test package without bin\D3D12\ (not for release).' -ForegroundColor Yellow
    } else {
        if (-not $AgilityDir) { Fail '-AgilityDir is required: build\native\bin\x64 of the NuGet package Microsoft.Direct3D.D3D12 1.620.x (or -NoAgility for a test package)' }
        $core = Join-Path $AgilityDir 'D3D12Core.dll'
        if (-not (Test-Path -LiteralPath $core -PathType Leaf)) { Fail "-AgilityDir: no D3D12Core.dll in $AgilityDir" }
        $fv = (Get-Item -LiteralPath $core).VersionInfo
        if ($fv.FileMajorPart -ne 1 -or $fv.FileMinorPart -ne 620) { Fail "-AgilityDir: D3D12Core.dll is version $($fv.FileVersion), not 1.620.x (agility.rs asks for 620)" }
        $agility = "$($fv.FileMajorPart).$($fv.FileMinorPart).$($fv.FileBuildPart)"
        # Microsoft's licence lets us redistribute the runtime if end users
        # get terms that protect it as much: its LICENSE.txt ships beside it.
        # It lies at the package's root, four levels above build\native\bin\x64.
        $agilityLicense = Join-Path $AgilityDir '..\..\..\..\LICENSE.txt'
        if (-not (Test-Path -LiteralPath $agilityLicense -PathType Leaf)) { Fail "-AgilityDir: no LICENSE.txt at the NuGet package's root ($agilityLicense); pass build\native\bin\x64 of an extracted package" }
        if (-not (Select-String -LiteralPath $agilityLicense -Pattern 'DISTRIBUTABLE CODE' -Quiet)) { Fail "-AgilityDir: $agilityLicense is not the Agility SDK licence" }
    }
    # The id compiled into the exe (build.rs, LARP_COMMIT) and written to BUILD.txt; the
    # checks below refuse a package whose exe says anything else.
    $buildId = if ($dirty) { "$commit-dirty" } else { $commit }

    if (-not $SkipBuild) {
        Step "cargo build --release -p chocolate --locked ($commit)"
        # Keep this machine's folders out of the binary: Cargo's registry, the
        # checkout and the toolchain become fixed names, and the exe names
        # only its .pdb's file name.
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        $rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
        $flags = @(
            "--remap-path-prefix=$cargoHome=/cargo",
            "--remap-path-prefix=$rustupHome=/rustup",
            "--remap-path-prefix=$repo=/chocolate",
            '-Clink-arg=/PDBALTPATH:%_PDB%'
        )
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
        # The commit compiled into the exe (apps\chocolate\build.rs reads
        # LARP_COMMIT; `chocolate --version` and the log's first line show it)
        # and the release's name (LARP_BUILD, the log and the window title).
        $env:LARP_COMMIT = $buildId
        $env:LARP_BUILD = "v$Version"
        $env:CARGO_TARGET_DIR = $TargetDir
        cargo build --release -p chocolate --locked
        if ($LASTEXITCODE -ne 0) { Fail "cargo build exited with $LASTEXITCODE" }
    }
    $exe = Join-Path $TargetDir 'release\chocolate.exe'
    # The build compiles the replacement shaders into <repo>\target\shader-replace.
    $shaders = Join-Path $repo 'target\shader-replace'
    if (-not (Test-Path $exe)) { Fail "$exe is not built" }
    if (-not (Test-Path $shaders)) { Fail "$shaders is not built" }

    Step "Staging $name"
    $stage = Join-Path $OutDir "stage\$name"
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    $bin = Join-Path $stage 'bin'
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    $win = Join-Path $repo 'packaging\windows'
    Copy-Item (Join-Path $win '*.cmd'), (Join-Path $win 'SETUP.txt') $stage
    Copy-Item (Join-Path $win 'bin\*') $bin
    Copy-Item 'LICENSE', 'NOTICE.md' $stage
    Copy-Item $exe $bin
    Copy-Item -Recurse $shaders (Join-Path $bin 'shader-replace')
    if ($Sdl3) {
        if (-not (Test-Path -LiteralPath $Sdl3 -PathType Leaf)) { Fail "-Sdl3: no file $Sdl3" }
        Copy-Item -LiteralPath $Sdl3 (Join-Path $bin 'SDL3.dll')
    }
    if ($AgilityDir) {
        $d3d = Join-Path $bin 'D3D12'
        New-Item -ItemType Directory -Force -Path $d3d | Out-Null
        Copy-Item -LiteralPath (Join-Path $AgilityDir 'D3D12Core.dll') $d3d
        $layers = Join-Path $AgilityDir 'd3d12SDKLayers.dll'
        if (Test-Path -LiteralPath $layers) { Copy-Item -LiteralPath $layers $d3d }
        Copy-Item -LiteralPath $agilityLicense (Join-Path $d3d 'LICENSE-Microsoft-D3D12.txt')
    }
    $bundled = @('chocolate.exe', 'shader-replace')
    if ($Sdl3) { $bundled += 'SDL3.dll' }
    if ($AgilityDir) { $bundled += "D3D12 Agility SDK $agility" }
    $exeHash = (Get-FileHash -Algorithm SHA256 (Join-Path $bin 'chocolate.exe')).Hash.ToLowerInvariant()
    $rustc = (rustc --version).Trim()
    $built = (Get-Date).ToUniversalTime().ToString('yyyy-MM-dd HH:mm UTC')
    $build = @(
        "CHOCOLATE v$Version (FULL - Windows x64)",
        "version  $Version",
        "commit   $commit$(if ($dirty) { ' (with uncommitted changes)' })",
        "build-id $buildId",
        "exe-sha256 $exeHash  bin\chocolate.exe",
        "target   $triple, cargo build --release -p chocolate --locked",
        "rustc    $rustc",
        "built    $built",
        "bundled  $($bundled -join ', ')"
    )
    [System.IO.File]::WriteAllLines((Join-Path $stage 'BUILD.txt'), $build, [System.Text.UTF8Encoding]::new($false))

    Step 'Checking the staged package'
    if (-not $NoAgility -and -not (Test-Path (Join-Path $bin 'D3D12\D3D12Core.dll'))) { Fail 'missing bin\D3D12\D3D12Core.dll' }
    if (-not $NoAgility -and -not (Test-Path (Join-Path $bin 'D3D12\LICENSE-Microsoft-D3D12.txt'))) { Fail 'missing bin\D3D12\LICENSE-Microsoft-D3D12.txt' }
    $requiredFiles = @('configure.cmd', 'series-s.cmd', 'series-x.cmd', 'runtimes.cmd', 'bin\runtimes.ps1', 'bin\runtimes.json', 'SETUP.txt', 'BUILD.txt', 'LICENSE', 'NOTICE.md',
                       'bin\chocolate.exe', 'bin\configure.ps1', 'bin\launch.ps1', 'bin\options.ps1', 'bin\options.default.ini')
    foreach ($f in $requiredFiles) {
        if (-not (Test-Path (Join-Path $stage $f))) { Fail "missing $f" }
    }
    $dxil = @(Get-ChildItem (Join-Path $bin 'shader-replace') -Filter *.dxil).Count
    if ($dxil -eq 0) { Fail 'bin\shader-replace holds no .dxil' }
    # The exe must be this build: same version and build id as BUILD.txt.
    # -SkipBuild with an exe from another commit fails here.
    $expected = "chocolate $Version (build $buildId)"
    $said = Get-ExeVersion (Join-Path $bin 'chocolate.exe')
    if ($said -ne $expected) { Fail "chocolate.exe --version says '$said', not '$expected' (a stale or foreign exe)" }
    # Only the layout's files: no game files, saves, logs, caches, symbols or settings.
    $allowedExtra = '^bin\\(SDL3\.dll|D3D12\\((D3D12Core|d3d12SDKLayers)\.dll|LICENSE-Microsoft-D3D12\.txt)|shader-replace\\[0-9a-f]{16}\.(vertex|pixel|compute|mesh)\.(dxil|interface|views))$'
    $files = @(Get-ChildItem -Recurse -File $stage)
    foreach ($file in $files) {
        $rel = $file.FullName.Substring($stage.Length + 1)
        if ($rel -notin $requiredFiles -and $rel -notmatch $allowedExtra) { Fail "unexpected file $rel" }
    }
    foreach ($script in Get-ChildItem $bin -Filter *.ps1) {
        $errors = $null
        [System.Management.Automation.Language.Parser]::ParseFile($script.FullName, [ref]$null, [ref]$errors) | Out-Null
        if ($errors) { Fail "$($script.Name) does not parse: $($errors[0].Message)" }
    }
    # No local machine paths: this user's folder, the checkout, the target folder.
    $local = @($env:USERPROFILE, $repo, $TargetDir) | Where-Object { $_ } | ForEach-Object { [regex]::Escape($_) }
    $pattern = '(?i)(' + ($local -join '|') + ')'
    foreach ($file in $files) {
        if ($file.Extension -in '.dxil') { continue }
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($file.FullName))
        $hit = [regex]::Match($text, $pattern)
        if ($hit.Success) { Fail "$($file.Name) names a local path: $($hit.Value)" }
    }
    Write-Host "  $($files.Count) files, $dxil replacement shaders, chocolate $Version, no local paths"

    Step "Writing $name.zip"
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $zip = Join-Path $OutDir "$name.zip"
    if (Test-Path $zip) { Remove-Item -Force $zip }
    $archive = [System.IO.Compression.ZipFile]::Open($zip, 'Create')
    try {
        foreach ($file in $files | Sort-Object FullName) {
            # Forward slashes and no wrapper folder: extracts in place.
            $entry = $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry, 'Optimal') | Out-Null
        }
    } finally { $archive.Dispose() }

    $check = [System.IO.Compression.ZipFile]::OpenRead($zip)
    try {
        if ($check.Entries.Count -ne $files.Count) { Fail "the zip holds $($check.Entries.Count) entries, not $($files.Count)" }
        $entry = $check.Entries | Where-Object FullName -eq 'bin/chocolate.exe'
        if (-not $entry) { Fail 'the zip has no bin/chocolate.exe' }
        # The exe as it comes out of the final zip: same bytes and build id.
        $probe = Join-Path $OutDir "probe-$([guid]::NewGuid().ToString('N'))"
        New-Item -ItemType Directory -Path $probe | Out-Null
        try {
            $out = Join-Path $probe 'chocolate.exe'
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $out)
            if ((Get-FileHash -Algorithm SHA256 $out).Hash.ToLowerInvariant() -ne $exeHash) { Fail 'bin/chocolate.exe in the zip differs from the staged exe' }
            $said = Get-ExeVersion $out
            if ($said -ne $expected) { Fail "the zipped chocolate.exe says '$said', not '$expected'" }
            $listed = ($check.Entries | Where-Object FullName -eq 'BUILD.txt')
            $reader = [System.IO.StreamReader]::new($listed.Open())
            try { $text = $reader.ReadToEnd() } finally { $reader.Dispose() }
            if ($text -notmatch "(?m)^build-id $([regex]::Escape($buildId))\r?$") { Fail 'BUILD.txt in the zip names another build id' }
            if ($text -notmatch "(?m)^exe-sha256 $exeHash ") { Fail 'BUILD.txt in the zip names another exe hash' }
        } finally { Remove-Item -Recurse -Force $probe }
    } finally { $check.Dispose() }

    $hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip`n", [System.Text.UTF8Encoding]::new($false))
    $mb = (Get-Item $zip).Length / 1MB
    Write-Host ("  {0} ({1:N1} MB)" -f $zip, $mb)
    Write-Host "  SHA-256 $hash"
    Write-Host "  build $buildId, bin\chocolate.exe SHA-256 $exeHash (checked inside the zip)"
} finally {
    foreach ($v in $savedEnv.Keys) { [System.Environment]::SetEnvironmentVariable($v, $savedEnv[$v], 'Process') }
    Pop-Location
}
