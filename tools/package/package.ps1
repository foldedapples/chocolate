<#
.SYNOPSIS
  Builds chocolate-next, stages and checks its Windows test package, writes
  chocolate-next-v<version>-<commit>-windows-x64.zip and its .sha256.

.DESCRIPTION
  Based on Chocolate main's tools/package/package.ps1 (layout, path
  remapping, the staged-file allow-list, the local-path scan, BUILD.txt, the
  check of the exe inside the final zip), with two pieces of VODKA's
  scripts/build-release.ps1: its release flags (fat LTO, one codegen unit,
  -C target-cpu=x86-64-v3, the portable baseline VODKA publishes; never
  native) and its build ID (VODKA_BUILD_ID, compiled into the exe by
  apps/larp/build.rs), looked for in the staged and the zipped exe so a stale
  exe cannot be packaged. VODKA's script is not used: it builds vodka.exe and
  the Tauri launcher, which still starts vodka.exe.

  Layout:
    series-s.cmd  series-x.cmd  runtimes.cmd  zip-logs.cmd
    SETUP.txt  BUILD.txt  CANDIDATE.md  LICENSE  licenses\
    bin\chocolate-next.exe  bin\launch.ps1  bin\runtimes.ps1  bin\runtimes.json
    bin\shader-replace\       (the build's replacement shaders, retired ones left out)
    packs-sample\             (docs/packs: README, schema, the sample pack)
  No runtime DLLs: runtimes.cmd downloads the Agility runtime, DLSS,
  Streamline and the rest from their publishers, hash-checked. Saves, caches,
  logs and packs live under %LOCALAPPDATA%\chocolate-next, never in the zip.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\package\package.ps1
#>
param(
    [string]$OutDir,
    # Cargo's target folder; defaults to CARGO_TARGET_DIR or <repo>\target.
    [string]$TargetDir,
    # Package an exe this script already built from this commit.
    [switch]$SkipBuild,
    # Allow uncommitted changes (BUILD.txt then says so).
    [switch]$AllowDirty
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$triple = 'x86_64-pc-windows-msvc'
if (-not $OutDir) { $OutDir = Join-Path $repo 'dist' }
if (-not $TargetDir) { $TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' } }
$OutDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)
$TargetDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($TargetDir)
$buildVars = 'CARGO_ENCODED_RUSTFLAGS', 'RUSTFLAGS', 'CARGO_TARGET_DIR', 'CARGO_PROFILE_RELEASE_LTO', 'CARGO_PROFILE_RELEASE_CODEGEN_UNITS', 'VODKA_BUILD_ID', 'DXC', 'CFLAGS_x86_64_pc_windows_msvc', 'CXXFLAGS_x86_64_pc_windows_msvc'
$savedEnv = @{}
foreach ($v in $buildVars) { $savedEnv[$v] = [System.Environment]::GetEnvironmentVariable($v, 'Process') }

function Fail([string]$Why) { Write-Host "PACKAGE CHECK FAILED: $Why" -ForegroundColor Red; exit 1 }
function Step([string]$What) { Write-Host "== $What" -ForegroundColor Cyan }

# Standard output of `<exe> <args>`, through Process: under 'Stop', Windows
# PowerShell turns a redirected stderr line (the runner logs there) into a
# terminating error.
function Invoke-Exe([string]$Exe, [string]$Arguments) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = $Arguments
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($info)
    $err = $p.StandardError.ReadToEndAsync()
    $out = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    [void]$err.Result
    return @{ Out = $out.Trim(); Code = $p.ExitCode }
}

# The build IDs (VODKA-BUILD-ID:<id>;) in an exe's bytes; exactly the expected one, or fail.
function Assert-BuildId([string]$Name, [byte[]]$Bytes, [string]$Expected) {
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString($Bytes)
    $ids = @([regex]::Matches($text, 'VODKA-BUILD-ID:([^;\x00]{1,80});') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
    if ($ids.Count -ne 1 -or $ids[0] -ne $Expected) {
        Fail "$Name has build ID $(if ($ids.Count) { $ids -join ', ' } else { 'none' }), not $Expected (a stale or foreign exe)"
    }
}

# dxc for build.rs's replacement shaders, as VODKA's release script finds it.
function Find-Dxc {
    if ($env:DXC) { return $env:DXC }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $versions = Get-ChildItem -LiteralPath $kits -Directory -ErrorAction SilentlyContinue |
        Where-Object Name -Match '^\d+\.\d+(\.\d+){0,2}$' | Sort-Object { [version]$_.Name } -Descending
    foreach ($v in $versions) {
        $c = Join-Path $v.FullName 'x64\dxc.exe'
        if (Test-Path -LiteralPath $c -PathType Leaf) { return $c }
    }
    $cmd = Get-Command dxc.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    Fail 'dxc.exe not found: install the Windows SDK or set DXC'
}

Push-Location $repo
try {
    $identity = Get-Content -Raw 'crates\larp-core\src\identity.rs'
    $fullVersion = ([regex]::Match($identity, 'pub const VERSION: &str = "([^"]+)"')).Groups[1].Value
    $version = ($fullVersion -split ' ')[0]
    if (-not $version) { Fail 'no VERSION in crates\larp-core\src\identity.rs' }
    $commit = (git rev-parse HEAD).Trim()
    $short = $commit.Substring(0, 12)
    $dirty = [bool](git status --porcelain --untracked-files=no)
    if ($dirty -and -not $AllowDirty) { Fail 'uncommitted changes; commit them or pass -AllowDirty' }
    $name = "chocolate-next-v$version-$($commit.Substring(0, 8))-windows-x64"
    $exe = Join-Path $TargetDir "$triple\release\chocolate-next.exe"

    if ($SkipBuild) {
        if (-not (Test-Path -LiteralPath $exe)) { Fail "$exe is not built" }
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($exe))
        $m = [regex]::Match($text, "VODKA-BUILD-ID:($short-\d{14}(-dirty)?);")
        if (-not $m.Success) { Fail "$exe was not built by this script from $short; run without -SkipBuild" }
        $buildId = $m.Groups[1].Value
    } else {
        $buildId = "$short-$((Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss'))$(if ($dirty) { '-dirty' })"
        Step "cargo build --release --locked -p larp --target $triple (build $buildId)"
        # Keep this machine's folders out of the binary: Cargo's registry, the
        # checkout and the toolchain become fixed names, and the exe names
        # only its .pdb's file name.
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        $rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
        $flags = @(
            '-Ctarget-cpu=x86-64-v3',
            "--remap-path-prefix=$cargoHome=/cargo",
            "--remap-path-prefix=$rustupHome=/rustup",
            "--remap-path-prefix=$repo=/chocolate-next",
            '-Clink-arg=/PDBALTPATH:%_PDB%'
        )
        # The vendored C (libopus' asserts) names its files by __FILE__: MSVC's
        # /d1trimfile drops the checkout's prefix. cc splits these variables on
        # spaces, so a checkout path with a space is left to the path check below.
        if ($repo -notmatch '\s') {
            $env:CFLAGS_x86_64_pc_windows_msvc = "/d1trimfile:$repo\"
            $env:CXXFLAGS_x86_64_pc_windows_msvc = "/d1trimfile:$repo\"
        }
        $env:DXC = Find-Dxc
        $env:RUSTFLAGS = $null
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
        $env:CARGO_TARGET_DIR = $TargetDir
        $env:CARGO_PROFILE_RELEASE_LTO = 'fat'
        $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
        $env:VODKA_BUILD_ID = $buildId
        # cargo reports progress on stderr: judged by the exit code alone.
        $ErrorActionPreference = 'Continue'
        cargo build --release --locked -p larp --target $triple
        $code = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
        if ($code -ne 0) { Fail "cargo build exited with $code" }
    }
    if (-not (Test-Path -LiteralPath $exe)) { Fail "$exe is not built" }
    Assert-BuildId 'the built exe' ([System.IO.File]::ReadAllBytes($exe)) $buildId

    # build.rs compiles the replacement shaders into <repo>\target\shader-replace,
    # whatever the target folder. Retired ones (shader_replace.rs RETIRED) are left out.
    $shaders = Join-Path $repo 'target\shader-replace'
    if (-not (Test-Path $shaders)) { Fail "$shaders is not built" }
    $replaceRs = Get-Content -Raw 'crates\larp-gpu\src\shader_replace.rs'
    $retiredBlock = [regex]::Match($replaceRs, '(?s)const RETIRED:\s*&\[&str\]\s*=\s*&\[(.*?)\];').Groups[1].Value
    $retired = @([regex]::Matches($retiredBlock, '"([0-9a-f]{16}\.(?:compute|pixel|vertex|mesh))"') | ForEach-Object { $_.Groups[1].Value })
    $sources = @(Get-ChildItem 'shaders\replace' -File | Where-Object Extension -In '.hlsl', '.views', '.interface' |
        Where-Object { $retired -notcontains [IO.Path]::GetFileNameWithoutExtension($_.Name).ToLowerInvariant() })
    $shaderFiles = foreach ($s in $sources) {
        $n = if ($s.Extension -eq '.hlsl') { [IO.Path]::ChangeExtension($s.Name, '.dxil') } else { $s.Name }
        $p = Join-Path $shaders $n
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { Fail "missing shader output $p" }
        $o = Get-Item -LiteralPath $p
        if ($s.Extension -eq '.hlsl' -and ($o.Length -lt 32 -or $o.LastWriteTimeUtc -lt $s.LastWriteTimeUtc)) { Fail "shader output $p is incomplete or older than its source" }
        $o
    }
    if (-not ($shaderFiles | Where-Object Extension -eq '.dxil')) { Fail 'no replacement shaders' }

    Step "Staging $name"
    $stage = Join-Path $OutDir "stage\$name"
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    $bin = Join-Path $stage 'bin'
    $lic = Join-Path $stage 'licenses'
    $packs = Join-Path $stage 'packs-sample'
    foreach ($d in $bin, (Join-Path $bin 'shader-replace'), $lic, $packs) { New-Item -ItemType Directory -Force -Path $d | Out-Null }
    $win = Join-Path $repo 'packaging\windows'
    # .cmd files with CRLF line ends, whatever the checkout's line ends are.
    foreach ($cmd in Get-ChildItem $win -Filter *.cmd -File) {
        $lines = [System.IO.File]::ReadAllText($cmd.FullName) -split "`r?`n"
        if ($lines[-1] -eq '') { $lines = $lines[0..($lines.Count - 2)] }
        [System.IO.File]::WriteAllText((Join-Path $stage $cmd.Name), (($lines -join "`r`n") + "`r`n"), [System.Text.Encoding]::ASCII)
    }
    Copy-Item (Join-Path $win 'SETUP.txt') $stage
    Copy-Item (Join-Path $win 'bin\*') $bin
    Copy-Item 'LICENSE', 'CANDIDATE.md' $stage
    Copy-Item $exe $bin
    foreach ($s in $shaderFiles) { Copy-Item -LiteralPath $s.FullName (Join-Path $bin 'shader-replace') }
    $licenses = [ordered]@{
        'D3D12MA-LICENSE.txt' = 'crates\larp-gpu\d3d12ma\LICENSE.txt'
        'D3D12MA-NOTICES.txt' = 'crates\larp-gpu\d3d12ma\NOTICES.txt'
        'VI-Ultrawide-CREDITS.txt' = 'crates\larp-ultrawide\CREDITS.txt'
        'opus-COPYING.txt' = 'third-party\opus-1.5.2\COPYING'
        'opus-AUTHORS.txt' = 'third-party\opus-1.5.2\AUTHORS'
        'libdeflate-COPYING.txt' = 'third-party\libdeflate-1.27\COPYING'
        'm0-trainer-engine-LICENSE.txt' = 'third-party\m0-trainer-engine\LICENSE'
        'm0-trainer-engine-ORIGIN.md' = 'third-party\m0-trainer-engine\ORIGIN.md'
    }
    foreach ($k in $licenses.Keys) { Copy-Item $licenses[$k] (Join-Path $lic $k) }
    Copy-Item 'docs\packs\*' $packs -Recurse

    $exeHash = (Get-FileHash -Algorithm SHA256 (Join-Path $bin 'chocolate-next.exe')).Hash.ToLowerInvariant()
    $rustc = (rustc --version).Trim()
    $build = @(
        "chocolate-next $fullVersion (EXPERIMENTAL - Windows x64; not a Chocolate release)",
        "version  $version",
        "commit   $commit$(if ($dirty) { ' (with uncommitted changes)' })",
        "branch   experimental/vodka-next",
        "build-id $buildId",
        "exe-sha256 $exeHash  bin\chocolate-next.exe",
        "target   $triple, cargo build --release --locked -p larp, fat LTO, 1 codegen unit, target-cpu=x86-64-v3 (AVX2)",
        "rustc    $rustc",
        "built    $((Get-Date).ToUniversalTime().ToString('yyyy-MM-dd HH:mm UTC'))",
        "shaders  $(@($shaderFiles | Where-Object Extension -eq '.dxil').Count) replacement shaders in bin\shader-replace",
        "bundled  no runtimes: runtimes.cmd -Action All installs them"
    )
    [System.IO.File]::WriteAllLines((Join-Path $stage 'BUILD.txt'), $build, [System.Text.UTF8Encoding]::new($false))

    Step 'Checking the staged package'
    $required = @('series-s.cmd', 'series-x.cmd', 'runtimes.cmd', 'zip-logs.cmd', 'SETUP.txt', 'BUILD.txt', 'CANDIDATE.md', 'LICENSE',
                  'bin\chocolate-next.exe', 'bin\launch.ps1', 'bin\runtimes.ps1', 'bin\runtimes.json',
                  'packs-sample\README.md', 'packs-sample\character.schema.json', 'packs-sample\sample\nova-flare\character.json') +
                @($licenses.Keys | ForEach-Object { "licenses\$_" })
    foreach ($f in $required) { if (-not (Test-Path (Join-Path $stage $f))) { Fail "missing $f" } }
    # Only the layout's files: no game files, DLLs, saves, logs, caches, symbols or settings.
    $allowedExtra = '^bin\\shader-replace\\[0-9a-f]{16}\.(vertex|pixel|compute|mesh)\.(dxil|interface|views)$'
    $files = @(Get-ChildItem -Recurse -File $stage)
    foreach ($file in $files) {
        $rel = $file.FullName.Substring($stage.Length + 1)
        if ($rel -notin $required -and $rel -notmatch $allowedExtra) { Fail "unexpected file $rel" }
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
        if ($file.Extension -eq '.dxil') { continue }
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($file.FullName))
        $hit = [regex]::Match($text, $pattern)
        if ($hit.Success) { Fail "$($file.Name) names a local path: $($hit.Value)" }
    }
    $said = (Invoke-Exe (Join-Path $bin 'chocolate-next.exe') '--version').Out
    if ($said -ne "chocolate-next $fullVersion") { Fail "chocolate-next.exe --version says '$said'" }
    Write-Host "  $($files.Count) files, $(@($shaderFiles | Where-Object Extension -eq '.dxil').Count) replacement shaders, $said, no local paths"

    Step "Writing $name.zip"
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $zip = Join-Path $OutDir "$name.zip"
    if (Test-Path $zip) { Remove-Item -Force $zip }
    $archive = [System.IO.Compression.ZipFile]::Open($zip, 'Create')
    try {
        foreach ($file in $files | Sort-Object FullName) {
            # Forward slashes, under one folder named like the zip.
            $entry = "$name/" + $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry, 'Optimal') | Out-Null
        }
    } finally { $archive.Dispose() }

    # The exe as it comes out of the final zip: same bytes and build ID.
    $check = [System.IO.Compression.ZipFile]::OpenRead($zip)
    try {
        if ($check.Entries.Count -ne $files.Count) { Fail "the zip holds $($check.Entries.Count) entries, not $($files.Count)" }
        $entry = $check.Entries | Where-Object FullName -eq "$name/bin/chocolate-next.exe"
        if (-not $entry) { Fail 'the zip has no bin/chocolate-next.exe' }
        $memory = New-Object System.IO.MemoryStream
        $stream = $entry.Open()
        try { $stream.CopyTo($memory) } finally { $stream.Dispose() }
        $bytes = $memory.ToArray()
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $zipped = -join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') })
        if ($zipped -ne $exeHash) { Fail 'bin/chocolate-next.exe in the zip differs from the staged exe' }
        Assert-BuildId 'the zipped exe' $bytes $buildId
    } finally { $check.Dispose() }

    $hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip`n", [System.Text.UTF8Encoding]::new($false))
    Write-Host ("  {0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
    Write-Host "  SHA-256 $hash"
    Write-Host "  build $buildId, bin\chocolate-next.exe SHA-256 $exeHash (checked inside the zip)"
} finally {
    foreach ($v in $savedEnv.Keys) { [System.Environment]::SetEnvironmentVariable($v, $savedEnv[$v], 'Process') }
    Pop-Location
}
