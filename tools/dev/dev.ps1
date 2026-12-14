<#
.SYNOPSIS
  One entry point for local building, testing, packaging and profiling of
  Chocolate (and, for comparison, chocolate-next, VODKA or LarpCity exes).

.DESCRIPTION
  Commands:
    status   What this PC has: PowerShell, admin or not, cargo, Python,
             PresentMon, nvidia-smi, WPR, PIX, the GPU performance counters.
    build    cargo build --release -p chocolate --locked (portable: refuses
             a target-cpu=native flag). -Diag: the diag profile with the
             diagnostics feature. -Tracy: also the tracy feature.
    test     cargo test --workspace --locked, checking every test binary
             printed its "test result:" line; the PR #376 blob-scoping test;
             the Python tool suites; a parse check of every .ps1. -Quick skips
             cargo.
    package  tools\package\package.ps1 (-AgilityDir or -NoAgility, -SkipBuild,
             -AllowDirty are passed on).
    run      One profiled launch of -Exe: cache cold, warm or the existing one,
             play.log captured, optional PresentMon capture and once-a-second
             process samples, zip-logs after a crash, then session.json/.md
             (tools\dev\devreport.py).
    compare  Several exes (-Exe a,b[,c]), runs alternated A B, B A, ... with
             medians; or -RunDirs to compare run folders already made.
    wpr      Prints the Windows Performance Recorder commands (they need an
             administrator prompt; this script never elevates).

  Every command takes -DryRun: it prints what it would run and runs nothing.
  run takes -FixtureLog (and -FixturePresentMon, -FixtureSamples) to make a
  run folder from files instead of launching anything, to check the report
  without the game.

  Nothing is downloaded, uploaded or changed outside -OutDir, except: `test`
  and `build` write cargo's target folder, `run -Cache existing -ClearCache`
  runs `<exe> cache clear shaders pipelines` (which moves those folders aside,
  deleting nothing), and a crash runs `<exe> zip-logs` (which writes its zip
  into the package's logs folder; a copy goes into the run folder).
  Reports hold no paths, user or computer names.

.EXAMPLE
  .\tools\dev\dev.ps1 status
.EXAMPLE
  .\tools\dev\dev.ps1 run -Exe .\target\release\chocolate.exe -GameExe 'D:\Games\Title\title.exe' -Cache cold -StartupOnly -NoPrompt
.EXAMPLE
  .\tools\dev\dev.ps1 compare -Exe C:\a\chocolate.exe, C:\b\chocolate-next.exe -Label main, next -GameExe $game -Route city-drive -Seconds 90
.EXAMPLE
  .\tools\dev\dev.ps1 run -Label fixture -FixtureLog .\tools\dev\fixtures\play-warm.txt
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)]
    [ValidateSet('status', 'build', 'test', 'package', 'run', 'compare', 'wpr')]
    [string]$Command,
    [switch]$DryRun,

    # build
    [switch]$Diag,
    [switch]$Tracy,
    # test
    [switch]$Quick,
    # package
    [string]$AgilityDir,
    [switch]$NoAgility,
    [switch]$AllowDirty,
    [switch]$SkipBuild,

    # run / compare: what to start
    [string[]]$Exe = @(),
    [string[]]$Label = @(),
    [string]$GameExe,
    # --console for the title (series-s or series-x); empty: the runner's own choice.
    [string]$Console = '',
    [string[]]$ExtraArgs = @(),
    # Variables for every run, then per exe (aligned with -Exe; they win over -Env).
    [hashtable]$Env = @{},
    [hashtable[]]$ExeEnv = @(),
    # cold: a new empty LARP_CACHE_DIR per run. warm: one LARP_CACHE_DIR per label
    # under -OutDir, kept between runs. existing: the runner's own cache folder.
    [ValidateSet('cold', 'warm', 'existing')][string]$Cache = 'warm',
    # With -Cache existing: `<exe> cache clear shaders pipelines` first (Chocolate only).
    [switch]$ClearCache,
    [string]$Route = 'session',
    # Capture length, and the wait after the world is built before it starts (-NoPrompt).
    [ValidateRange(10, 3600)][int]$Seconds = 90,
    [ValidateRange(0, 600)][int]$WarmupSeconds = 20,
    # Stop 5 s after the menu takes input: cold/warm startup timing with no playing.
    [switch]$StartupOnly,
    [ValidateRange(1, 240)][int]$StartupTimeoutMinutes = 45,
    # Without it, press Enter at the start of the route to capture.
    [switch]$NoPrompt,
    # Leave the runner running after the capture.
    [switch]$KeepRunning,
    [string]$PresentMon,
    [switch]$NoPresentMon,
    [switch]$NoSampling,
    # compare
    [ValidateRange(1, 20)][int]$Rounds = 3,
    [ValidateRange(0, 5)][int]$WarmupRounds = 1,
    [string[]]$RunDirs = @(),
    # Default: tools\dev\results.
    [string]$OutDir = '',
    # run without launching: make the run folder from these files.
    [string]$FixtureLog,
    [string]$FixturePresentMon,
    [string]$FixtureSamples
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$Repo = (Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) '..\..')).Path
$Inv = [Globalization.CultureInfo]::InvariantCulture
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $OutDir) { $OutDir = Join-Path $Here 'results' }
$OutDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)

# The markers the run loop waits for: crates/larp-gpu/src/pipeline/make.rs (and
# apps/chocolate/src/startup_report.rs MARKERS).
$MenuMarker = "pipelines: every queued one is made, the title gets its input"
$WorldMarker = "pipelines: the title's render phases are built"

function Write-Step([string]$What) { Write-Host "== $What" -ForegroundColor Cyan }

function Format-Command([string]$File, [string[]]$Arguments) {
    $quoted = foreach ($a in @($File) + $Arguments) { if ($a -match '\s') { '"' + $a + '"' } else { $a } }
    '> ' + ($quoted -join ' ')
}

# Runs a native command (or prints it with -DryRun); returns its exit code.
function Invoke-Native([string]$File, [string[]]$Arguments = @()) {
    Write-Host (Format-Command $File $Arguments) -ForegroundColor DarkGray
    if ($DryRun) { return 0 }
    & $File @Arguments | Out-Host
    return $LASTEXITCODE
}

# cmd's own 2>&1, so Windows PowerShell 5.1 does not turn cargo's stderr into
# errors; the output is shown and kept in $Log.
function Invoke-Logged([string]$Line, [string]$Log) {
    Write-Host "> $Line" -ForegroundColor DarkGray
    if ($DryRun) { return 0 }
    cmd.exe /d /c "$Line 2>&1" | Tee-Object -FilePath $Log | Out-Host
    return $LASTEXITCODE
}

function Test-Admin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    (New-Object Security.Principal.WindowsPrincipal($id)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Find-Tool([string]$Name) {
    $c = Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return $c.Source }
    $null
}

# Python 3.10+ as a command array: python, else the py launcher.
function Get-Python {
    foreach ($candidate in @(@('python'), @('py', '-3'))) {
        $path = Find-Tool $candidate[0]
        if (-not $path) { continue }
        $rest = @($candidate | Select-Object -Skip 1)
        try {
            # No quotes inside: Windows PowerShell 5.1 drops them on the way to a native program.
            $v = & $path @rest -c 'import sys; print(sys.version_info[0] * 100 + sys.version_info[1])' 2>$null
        } catch { continue }
        if ($LASTEXITCODE -eq 0 -and "$v" -match '^\d+$' -and [int]"$v" -ge 310) { return , (@($path) + $rest) }
    }
    $null
}

function Invoke-Python([string[]]$Arguments) {
    $py = Get-Python
    if (-not $py) {
        Write-Warning 'Python 3.10 or newer was not found (python or py -3 on PATH); the report step is skipped.'
        return 1
    }
    $file = $py[0]
    $rest = @($py | Select-Object -Skip 1) + $Arguments
    Invoke-Native $file $rest
}

function Find-PresentMon {
    if ($NoPresentMon) { return $null }
    if ($PresentMon) {
        if (-not (Test-Path -LiteralPath $PresentMon -PathType Leaf)) { throw "-PresentMon: no file $PresentMon" }
        return (Resolve-Path -LiteralPath $PresentMon).Path
    }
    $c = Get-Command 'PresentMon*.exe' -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return $c.Source }
    $null
}

# A LARP_* setting whose value is not a path: what a report may hold
# (the same rule as tools/bench/report.py public_env).
function Get-PublicEnv([hashtable]$Vars) {
    $out = [ordered]@{}
    foreach ($k in ($Vars.Keys | Sort-Object)) {
        $v = [string]$Vars[$k]
        if ($k -notmatch '^LARP_[A-Z0-9_]{1,60}$') { continue }
        if ($v -match '([A-Za-z]:[\\/])|(^[\\/])|(\\\\)|(/home/)|(/Users/)') { continue }
        $out[$k] = $v
    }
    $out
}

function Get-ExeVersion([string]$File) {
    try {
        $info = New-Object System.Diagnostics.ProcessStartInfo
        $info.FileName = $File
        $info.Arguments = '--version'
        $info.UseShellExecute = $false
        $info.CreateNoWindow = $true
        $info.RedirectStandardOutput = $true
        $info.RedirectStandardError = $true
        $p = [System.Diagnostics.Process]::Start($info)
        $err = $p.StandardError.ReadToEndAsync()
        $out = $p.StandardOutput.ReadToEnd()
        if (-not $p.WaitForExit(15000)) { $p.Kill(); return $null }
        [void]$err.Result
        $lines = @($out -split "`r?`n" | Where-Object { $_.Trim() })
        if ($lines.Count -eq 0) { return $null }
        return $lines[-1].Trim()
    } catch { return $null }
}

function Write-Json($Object, [string]$Path) {
    [IO.File]::WriteAllText($Path, ($Object | ConvertTo-Json -Depth 6), $Utf8)
}

function Format-Number($Value, [string]$Format = '0.0') {
    # Not -eq '': PowerShell compares 0 -eq '' as numbers, and says yes.
    if ($null -eq $Value -or ($Value -is [string] -and $Value.Length -eq 0)) { return '' }
    ([double]$Value).ToString($Format, $Inv)
}

# ---------------------------------------------------------------- sampling

$SampleHeader = 'utc,phase,cpu_percent,working_set_mb,private_mb,gpu_3d_percent,gpu_dedicated_mb,gpu_shared_mb,nv_gpu_util_percent,nv_mem_used_mb,nv_mem_total_mb,nv_clock_mhz,nv_power_w,nv_temp_c'

function New-SampleState([System.Diagnostics.Process]$Proc) {
    @{ id = $Proc.Id; lastCpu = $null; lastAt = $null; cores = [Environment]::ProcessorCount; nvsmi = (Find-Tool 'nvidia-smi') }
}

# One line of samples.csv. The GPU counters (English names; empty on a Windows
# in another language) need no administrator; nvidia-smi is the whole card's.
function Get-SampleLine($State, [System.Diagnostics.Process]$Proc, [string]$Phase) {
    $now = [DateTime]::UtcNow
    $cpu = $null; $ws = $null; $priv = $null
    try {
        $Proc.Refresh()
        $t = $Proc.TotalProcessorTime.TotalMilliseconds
        if ($null -ne $State.lastAt) {
            $wall = ($now - $State.lastAt).TotalMilliseconds
            if ($wall -gt 0) { $cpu = 100 * ($t - $State.lastCpu) / ($wall * $State.cores) }
        }
        $State.lastCpu = $t; $State.lastAt = $now
        $ws = $Proc.WorkingSet64 / 1MB
        $priv = $Proc.PrivateMemorySize64 / 1MB
    } catch { }
    $g3d = $null; $ded = $null; $sh = $null
    $id = $State.id
    $paths = @(
        "\GPU Engine(pid_${id}_*engtype_3D)\Utilization Percentage",
        "\GPU Process Memory(pid_${id}_*)\Dedicated Usage",
        "\GPU Process Memory(pid_${id}_*)\Shared Usage"
    )
    try {
        $samples = @((Get-Counter -Counter $paths -MaxSamples 1 -ErrorAction SilentlyContinue).CounterSamples)
        foreach ($s in $samples) {
            if ($s.Path -like '*utilization percentage') { $g3d = [double]$g3d + $s.CookedValue }
            elseif ($s.Path -like '*dedicated usage') { $ded = [double]$ded + $s.CookedValue / 1MB }
            elseif ($s.Path -like '*shared usage') { $sh = [double]$sh + $s.CookedValue / 1MB }
        }
    } catch { }
    $nv = @('', '', '', '', '', '')
    if ($State.nvsmi) {
        try {
            $q = & $State.nvsmi '--query-gpu=utilization.gpu,memory.used,memory.total,clocks.gr,power.draw,temperature.gpu' '--format=csv,noheader,nounits' 2>$null |
                Select-Object -First 1
            if ($q) {
                $nv = @($q -split ',' | ForEach-Object { $x = $_.Trim(); if ($x -match '^[\d.]+$') { $x } else { '' } })
                while ($nv.Count -lt 6) { $nv += '' }
            }
        } catch { }
    }
    $fields = @($now.ToString('o'), $Phase, (Format-Number $cpu), (Format-Number $ws '0'), (Format-Number $priv '0'),
        (Format-Number $g3d), (Format-Number $ded '0'), (Format-Number $sh '0')) + $nv[0..5]
    $fields -join ','
}

# Enter pressed in this console, without blocking (false where there is no console).
function Test-EnterPressed {
    try {
        while ([Console]::KeyAvailable) {
            if ([Console]::ReadKey($true).Key -eq 'Enter') { return $true }
        }
    } catch { }
    $false
}

# ---------------------------------------------------------------- run

function Invoke-Run([string]$RunExe, [string]$RunLabel, [hashtable]$RunEnv, [int]$Index, [string]$Root, [string]$CacheMode) {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
    $dir = Join-Path $Root ('{0:D2}-{1}-{2}-{3}' -f $Index, $RunLabel, $CacheMode, $stamp)
    $meta = [ordered]@{
        schema = 'chocolate-dev-run/1'; label = $RunLabel; cache = $CacheMode; route = $Route; run_index = $Index
        exe_name = $null; exe_sha256 = $null; version = $null
        launch_utc = $null; capture_start_utc = $null; capture_end_utc = $null
        startup_only = [bool]$StartupOnly; seconds = $Seconds; console = $Console
        presentmon = $false; presentmon_exit = $null; sampling = -not $NoSampling
        exit_code = $null; stopped_by_script = $false; timed_out = $false; zip_logs = $null
        env = $null
    }

    if ($FixtureLog) {
        Write-Step "run (fixture): $RunLabel -> $dir"
        if ($DryRun) { Write-Host "would copy $FixtureLog into $dir\play.log and write session.json"; return $dir }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Copy-Item -LiteralPath $FixtureLog (Join-Path $dir 'play.log')
        if ($FixturePresentMon) { Copy-Item -LiteralPath $FixturePresentMon (Join-Path $dir 'presentmon.csv'); $meta.presentmon = $true }
        if ($FixtureSamples) { Copy-Item -LiteralPath $FixtureSamples (Join-Path $dir 'samples.csv') } else { $meta.sampling = $false }
        $meta.env = Get-PublicEnv $RunEnv
        Write-Json $meta (Join-Path $dir 'meta.json')
        [void](Invoke-Python @((Join-Path $Here 'devreport.py'), 'session', $dir))
        return $dir
    }

    if (-not $GameExe) { throw '-GameExe is required for run and compare (or -FixtureLog)' }
    if (-not $DryRun) {
        foreach ($p in @($RunExe, $GameExe)) { if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw "Not found: $p" } }
    }

    # The child's variables: -Env, then this exe's, then the cache folder.
    $vars = @{}
    foreach ($k in $Env.Keys) { $vars[$k] = [string]$Env[$k] }
    foreach ($k in $RunEnv.Keys) { $vars[$k] = [string]$RunEnv[$k] }
    $unset = @()
    switch ($CacheMode) {
        'cold' {
            $vars['LARP_CACHE_DIR'] = Join-Path $OutDir "cache\$RunLabel-cold-$stamp"
            # A pipelines folder set elsewhere would keep its blobs: not cold.
            if (-not $vars.ContainsKey('LARP_PIPELINE_CACHE_DIR')) { $unset += 'LARP_PIPELINE_CACHE_DIR' }
        }
        'warm' {
            if (-not $vars.ContainsKey('LARP_CACHE_DIR')) { $vars['LARP_CACHE_DIR'] = Join-Path $OutDir "cache\$RunLabel" }
            $c = $vars['LARP_CACHE_DIR']
            if (-not (Test-Path -LiteralPath $c) -or -not (Get-ChildItem -LiteralPath $c -Force -ErrorAction SilentlyContinue | Select-Object -First 1)) {
                Write-Warning "warm run with an empty cache folder: this run fills it and is effectively cold"
            }
        }
        'existing' { }
    }
    if ($CacheMode -eq 'cold' -and $env:LARP_PIPELINE_CACHE_DIR) {
        Write-Warning 'LARP_PIPELINE_CACHE_DIR is set in this window; it is left out of the cold run.'
    }
    Write-Host 'A pipeline_cache_dir in the title''s settings.ini still applies (docs/perf/local-profiling.md).' -ForegroundColor DarkGray

    $pm = Find-PresentMon
    $argLine = 'run "' + $GameExe + '" --execute'
    # Chocolate's window before the game waits for a key: a measured run starts without it. A
    # build from before the window has no --no-prelaunch, so the runner is asked first.
    if ((Test-Path -LiteralPath $RunExe -PathType Leaf) -and ((& $RunExe run --help | Out-String) -match '--no-prelaunch')) { $argLine += ' --no-prelaunch' }
    if ($Console) { $argLine += " --console $Console" }
    foreach ($a in $ExtraArgs) { $argLine += ' ' + $(if ($a -match '\s') { '"' + $a + '"' } else { $a }) }

    Write-Step "run: $RunLabel ($CacheMode cache) -> $dir"
    foreach ($k in ($vars.Keys | Sort-Object)) { Write-Host "   set $k=$($vars[$k])" -ForegroundColor DarkGray }
    foreach ($k in $unset) { Write-Host "   unset $k" -ForegroundColor DarkGray }
    if ($CacheMode -eq 'existing' -and $ClearCache) {
        [void](Invoke-Native $RunExe @('cache', 'clear', 'shaders', 'pipelines'))
    }
    Write-Host "> `"$RunExe`" $argLine   (stdout -> play.log, stderr -> stderr.log)" -ForegroundColor DarkGray
    if ($pm) {
        Write-Host "> `"$pm`" --process_id <pid> --output_file presentmon.csv --timed $Seconds --terminate_after_timed --no_console_stats --stop_existing_session" -ForegroundColor DarkGray
        if (-not (Test-Admin)) { Write-Warning 'PresentMon usually needs an administrator prompt (or membership of Performance Log Users); without it the capture may be empty.' }
    } else {
        Write-Host '   PresentMon: not used (not on PATH and no -PresentMon); frame figures come from play.log only.' -ForegroundColor DarkGray
    }
    if (-not $NoSampling) { Write-Host '   sampling once a second: CPU %, working set, private bytes, GPU 3D %, GPU memory; nvidia-smi if present' -ForegroundColor DarkGray }
    if ($StartupOnly) { Write-Host "   stops 5 s after the menu takes input (timeout $StartupTimeoutMinutes min)" -ForegroundColor DarkGray }
    elseif ($NoPrompt) { Write-Host "   captures $Seconds s from $WarmupSeconds s after the world is built" -ForegroundColor DarkGray }
    else { Write-Host "   captures $Seconds s from when you press Enter here" -ForegroundColor DarkGray }
    if ($DryRun) { return $dir }

    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $meta.exe_name = [IO.Path]::GetFileName($RunExe)
    $meta.exe_sha256 = (Get-FileHash -LiteralPath $RunExe -Algorithm SHA256).Hash.ToLowerInvariant()
    $meta.version = Get-ExeVersion $RunExe
    $meta.env = Get-PublicEnv $vars
    $log = Join-Path $dir 'play.log'
    $samplesPath = Join-Path $dir 'samples.csv'
    if (-not $NoSampling) { [IO.File]::WriteAllText($samplesPath, $SampleHeader + "`r`n", $Utf8) }

    $saved = @{}
    foreach ($k in @($vars.Keys) + $unset) { $saved[$k] = [Environment]::GetEnvironmentVariable($k) }
    try {
        foreach ($k in $vars.Keys) { [Environment]::SetEnvironmentVariable($k, $vars[$k]) }
        foreach ($k in $unset) { [Environment]::SetEnvironmentVariable($k, $null) }
        $launch = [DateTime]::UtcNow
        $proc = Start-Process -FilePath $RunExe -ArgumentList $argLine -WorkingDirectory (Split-Path -Parent $GameExe) `
            -RedirectStandardOutput $log -RedirectStandardError (Join-Path $dir 'stderr.log') -PassThru
    } finally {
        foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) }
    }
    $null = $proc.Handle  # keeps the handle, so ExitCode is there after the exit
    $meta.launch_utc = $launch.ToString('o')

    $state = New-SampleState $proc
    $reader = $null
    $phase = 'startup'; $menuAt = $null; $worldAt = $null; $captureAt = $null; $pmProc = $null; $prompted = $false
    $deadline = $launch.AddMinutes($StartupTimeoutMinutes)
    try {
        while (-not $proc.HasExited) {
            $tick = [DateTime]::UtcNow
            if (-not $NoSampling) { [IO.File]::AppendAllText($samplesPath, (Get-SampleLine $state $proc $phase) + "`r`n", $Utf8) }
            if (-not $reader -and (Test-Path -LiteralPath $log)) {
                $fs = New-Object IO.FileStream($log, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
                $reader = New-Object IO.StreamReader($fs, $Utf8)
            }
            if ($reader) {
                $new = $reader.ReadToEnd()
                if (-not $menuAt -and $new.Contains($MenuMarker)) { $menuAt = [DateTime]::UtcNow; Write-Host "   menu takes input after $([int]($menuAt - $launch).TotalSeconds) s" }
                if (-not $worldAt -and $new.Contains($WorldMarker)) { $worldAt = [DateTime]::UtcNow; Write-Host "   world render setup after $([int]($worldAt - $launch).TotalSeconds) s" }
            }
            $now = [DateTime]::UtcNow
            if ($phase -eq 'startup') {
                $begin = $false
                if ($StartupOnly) {
                    if ($menuAt -and $now -ge $menuAt.AddSeconds(5)) { break }
                } elseif ($NoPrompt) {
                    $begin = $worldAt -and $now -ge $worldAt.AddSeconds($WarmupSeconds)
                } else {
                    if (-not $prompted) { Write-Host "   At the start of route '$Route', press Enter here to capture $Seconds s." -ForegroundColor Yellow; $prompted = $true }
                    $begin = Test-EnterPressed
                }
                if (-not $begin -and -not $menuAt -and $now -ge $deadline) {
                    Write-Warning "the menu did not take input within $StartupTimeoutMinutes min; stopping"
                    $meta.timed_out = $true
                    break
                }
                if ($begin) {
                    $phase = 'capture'; $captureAt = [DateTime]::UtcNow
                    $meta.capture_start_utc = $captureAt.ToString('o')
                    Write-Host "   capturing $Seconds s" -ForegroundColor Green
                    if ($pm) {
                        $pmArgs = "--process_id $($proc.Id) --output_file `"$(Join-Path $dir 'presentmon.csv')`" --timed $Seconds --terminate_after_timed --no_console_stats --stop_existing_session"
                        $pmProc = Start-Process -FilePath $pm -ArgumentList $pmArgs -PassThru `
                            -RedirectStandardOutput (Join-Path $dir 'presentmon.out') -RedirectStandardError (Join-Path $dir 'presentmon.err')
                        $null = $pmProc.Handle
                        $meta.presentmon = $true
                    }
                }
            } elseif ($phase -eq 'capture' -and $now -ge $captureAt.AddSeconds($Seconds)) {
                $meta.capture_end_utc = [DateTime]::UtcNow.ToString('o')
                $phase = 'after'
                if ($pmProc) { [void]$pmProc.WaitForExit(30000); if ($pmProc.HasExited) { $meta.presentmon_exit = $pmProc.ExitCode } }
                Write-Host '   capture done'
                if (-not $KeepRunning) { break }
            }
            $left = 1000 - ([DateTime]::UtcNow - $tick).TotalMilliseconds
            if ($left -gt 0) { Start-Sleep -Milliseconds ([int]$left) }
        }
    } finally {
        if ($reader) { $reader.Dispose() }
        if (-not $proc.HasExited -and -not $KeepRunning) {
            Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue
            [void]$proc.WaitForExit(15000)
            $meta.stopped_by_script = $true
        }
        if ($phase -eq 'capture' -and -not $meta.capture_end_utc) { $meta.capture_end_utc = [DateTime]::UtcNow.ToString('o') }
    }
    if ($KeepRunning -and -not $proc.HasExited) {
        Write-Host '   the runner is still running (-KeepRunning); its exit code is not recorded'
    } else {
        $proc.WaitForExit()
        $meta.exit_code = $proc.ExitCode
        Write-Host "   exit code $($proc.ExitCode)$(if ($meta.stopped_by_script) { ' (stopped by this script)' })"
    }

    # A crash: the logs and settings zip-logs gathers (crashes.log, settings.ini, pipeline notes).
    if ($null -ne $meta.exit_code -and $meta.exit_code -ne 0 -and -not $meta.stopped_by_script) {
        Write-Step 'non-zero exit: zip-logs'
        $out = cmd.exe /d /c "`"$RunExe`" zip-logs 2>&1"
        $out | Out-Host
        $zip = @($out | ForEach-Object { if ("$_" -match 'Logs zipped \(\d+ KB\): (.+\.zip)\s*$') { $Matches[1] } }) | Select-Object -Last 1
        if ($zip -and (Test-Path -LiteralPath $zip)) {
            Copy-Item -LiteralPath $zip (Join-Path $dir 'zip-logs.zip')
            $meta.zip_logs = 'zip-logs.zip'
            Write-Host '   copied into the run folder as zip-logs.zip (review it before sharing; play.log of this run is beside it)'
        }
    }
    Write-Json $meta (Join-Path $dir 'meta.json')
    [void](Invoke-Python @((Join-Path $Here 'devreport.py'), 'session', $dir))
    $dir
}

# ---------------------------------------------------------------- commands

switch ($Command) {
    'status' {
        Write-Step 'status (nothing is changed)'
        $rows = [ordered]@{
            'PowerShell'          = $PSVersionTable.PSVersion.ToString()
            'Administrator'       = [string](Test-Admin)
            'cargo'               = $(if (Find-Tool 'cargo') { (cargo --version) } else { 'not found' })
            'Python 3.10+'        = $(if ($py = Get-Python) { $py -join ' ' } else { 'not found (reports need it)' })
            'PresentMon'          = $(if ($p = Find-PresentMon) { $p } else { 'not found (optional: -PresentMon <path>)' })
            'nvidia-smi'          = $(if (Find-Tool 'nvidia-smi') { 'found' } else { 'not found (optional)' })
            'wpr'                 = $(if (Find-Tool 'wpr') { 'found (needs an administrator prompt)' } else { 'not found' })
            'PIX'                 = $(if ($env:ProgramFiles -and (Test-Path (Join-Path $env:ProgramFiles 'Microsoft PIX'))) { 'installed (LARP_PIX=1 loads its capturer)' } else { 'not installed (optional)' })
            'GPU counters'        = $(if (Get-Counter -ListSet 'GPU Engine', 'GPU Process Memory' -ErrorAction SilentlyContinue) { 'GPU Engine, GPU Process Memory' } else { 'not available (English counter names only)' })
            'Tracy feature'       = $(if (Select-String -LiteralPath (Join-Path $Repo 'apps\chocolate\Cargo.toml') -Pattern '^tracy\s*=' -Quiet) { 'yes (build -Tracy)' } else { 'no' })
            'Logical processors'  = [string][Environment]::ProcessorCount
        }
        foreach ($k in $rows.Keys) { Write-Host ('{0,-20}{1}' -f $k, $rows[$k]) }
    }

    'build' {
        # Portable builds only: a target-cpu=native exe does not start on another processor.
        $sources = @{
            'RUSTFLAGS' = $env:RUSTFLAGS; 'CARGO_ENCODED_RUSTFLAGS' = $env:CARGO_ENCODED_RUSTFLAGS
            'CARGO_BUILD_RUSTFLAGS' = $env:CARGO_BUILD_RUSTFLAGS; 'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS' = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
        }
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        foreach ($f in @((Join-Path $Repo '.cargo\config.toml'), (Join-Path $Repo '.cargo\config'), (Join-Path $cargoHome 'config.toml'), (Join-Path $cargoHome 'config'))) {
            if (Test-Path -LiteralPath $f) { $sources[$f] = Get-Content -Raw -LiteralPath $f }
        }
        foreach ($k in $sources.Keys) {
            if ($sources[$k] -and $sources[$k] -match 'target-cpu\s*=\s*"?native') { throw "build: $k asks for target-cpu=native; remove it (the exe must run on any x86-64 processor)" }
        }
        $features = @()
        if ($Diag) { $features += 'diagnostics' }
        if ($Tracy) { $features += 'tracy' }
        $cargoArgs = @('build')
        $cargoArgs += $(if ($Diag) { @('--profile', 'diag') } else { @('--release') })
        $cargoArgs += @('-p', 'chocolate', '--locked')
        if ($features) { $cargoArgs += @('--features', ($features -join ',')) }
        Write-Step "build ($(if ($Diag) { 'diag' } else { 'release' }), portable x86-64)"
        Push-Location $Repo
        try { $code = Invoke-Native 'cargo' $cargoArgs } finally { Pop-Location }
        if ($code -ne 0) { throw "cargo build exited with $code" }
        if (-not $DryRun) {
            $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Repo 'target' }
            $built = Join-Path $target $(if ($Diag) { 'diag\chocolate.exe' } else { 'release\chocolate.exe' })
            Write-Host "built: $built"
            Write-Host "SHA-256: $((Get-FileHash -LiteralPath $built -Algorithm SHA256).Hash.ToLowerInvariant())"
            Write-Host "version: $(Get-ExeVersion $built)"
        }
    }

    'test' {
        $failed = @()
        New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
        if (-not $Quick) {
            Push-Location $Repo
            try {
                Write-Step 'cargo test --workspace --locked'
                $log = Join-Path $OutDir 'cargo-test.log'
                $code = Invoke-Logged 'cargo test --workspace --locked' $log
                if ($code -ne 0) { $failed += "cargo test exited with $code" }
                if (-not $DryRun) {
                    # testing.md: a binary that stops mid-run can still exit 0.
                    $text = Get-Content -LiteralPath $log
                    $started = @($text | Where-Object { $_ -match '^\s+(Running|Doc-tests) ' }).Count
                    $results = @($text | Where-Object { $_ -match '^test result: ' }).Count
                    Write-Host "test binaries started: $started, with a 'test result:' line: $results"
                    if ($started -eq 0 -or $started -ne $results) { $failed += "only $results of $started test binaries printed 'test result:'" }
                }
                Write-Step 'PR #376 blob scoping test'
                $log376 = Join-Path $OutDir 'cargo-test-376.log'
                $code = Invoke-Logged 'cargo test -p larp-gpu --lib legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory' $log376
                if (-not $DryRun -and ($code -ne 0 -or -not (Select-String -LiteralPath $log376 -Pattern 'test result: ok\. 1 passed' -Quiet))) { $failed += 'PR #376 test did not pass' }
            } finally { Pop-Location }
        }
        Write-Step 'Python tool suites'
        foreach ($suite in @(@('tools\bench', 'test_*.py'), @('tools\frame-report', 'test_*.py'), @('tools\queue-report', 'test_*.py'),
                @('tools\measure\tests', 'test_*.py'), @('tools\dev', 'test_*.py'))) {
            $code = Invoke-Python @('-m', 'unittest', 'discover', '-s', (Join-Path $Repo $suite[0]), '-p', $suite[1])
            if ($code -ne 0) { $failed += "Python tests in $($suite[0])" }
        }
        Write-Step 'PowerShell parse check'
        $scripts = @(Get-ChildItem -Path (Join-Path $Repo 'tools'), (Join-Path $Repo 'packaging') -Recurse -Filter '*.ps1' -File)
        foreach ($s in $scripts) {
            $tokens = $null; $errors = $null
            [void][System.Management.Automation.Language.Parser]::ParseFile($s.FullName, [ref]$tokens, [ref]$errors)
            if ($errors) { $failed += "parse errors in $($s.Name)"; $errors | ForEach-Object { Write-Host "   $($s.Name): $($_.Message)" -ForegroundColor Red } }
        }
        Write-Host "parsed $($scripts.Count) scripts"
        if ($failed) { $failed | ForEach-Object { Write-Host "FAILED: $_" -ForegroundColor Red }; exit 1 }
        Write-Host 'all passed' -ForegroundColor Green
    }

    'package' {
        $splat = @{}
        if ($AgilityDir) { $splat['AgilityDir'] = $AgilityDir }
        if ($NoAgility) { $splat['NoAgility'] = $true }
        if ($SkipBuild) { $splat['SkipBuild'] = $true }
        if ($AllowDirty) { $splat['AllowDirty'] = $true }
        $script = Join-Path $Repo 'tools\package\package.ps1'
        Write-Step 'package'
        Write-Host ("> $script " + (($splat.Keys | ForEach-Object { if ($splat[$_] -is [bool]) { "-$_" } else { "-$_ $($splat[$_])" } }) -join ' ')) -ForegroundColor DarkGray
        if (-not $DryRun) { & $script @splat; exit $LASTEXITCODE }
    }

    'run' {
        if (-not $FixtureLog -and $Exe.Count -ne 1) { throw 'run takes one -Exe (compare takes several)' }
        $runExe = if ($Exe.Count) { $Exe[0] } else { '' }
        $runLabel = if ($Label.Count) { $Label[0] } elseif ($runExe) { [IO.Path]::GetFileNameWithoutExtension($runExe) } else { 'fixture' }
        $runEnv = if ($ExeEnv.Count) { $ExeEnv[0] } else { @{} }
        $root = Join-Path $OutDir 'runs'
        $dir = Invoke-Run $runExe $runLabel $runEnv 0 $root $Cache
        Write-Host "run folder: $dir"
    }

    'compare' {
        $root = Join-Path $OutDir ('compare\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
        $measured = @()
        if ($RunDirs.Count) {
            $measured = @($RunDirs | ForEach-Object { (Resolve-Path -Path $_).Path })
        } else {
            if ($Exe.Count -lt 2 -or $Exe.Count -gt 4) { throw 'compare takes 2 to 4 -Exe (or -RunDirs)' }
            $labels = @(for ($i = 0; $i -lt $Exe.Count; $i++) {
                    if ($i -lt $Label.Count) { $Label[$i] } else { [IO.Path]::GetFileNameWithoutExtension($Exe[$i]) + "-$i" }
                })
            if (@($labels | Select-Object -Unique).Count -ne $labels.Count) { throw "labels must differ: $($labels -join ', ')" }
            # Cold runs need no warm-up; warm ones discard -WarmupRounds rounds that fill each label's cache.
            $warm = if ($Cache -eq 'cold') { 0 } else { $WarmupRounds }
            $step = 0
            for ($r = 0; $r -lt $warm + $Rounds; $r++) {
                # A B C, C B A, A B C, ...: drift falls on every side alike.
                $order = @(0..($Exe.Count - 1))
                if ($r % 2) { [array]::Reverse($order) }
                foreach ($i in $order) {
                    $isWarmup = $r -lt $warm
                    $tag = if ($isWarmup) { "warm-up $($r + 1) of $warm (discarded)" } else { "round $($r - $warm + 1) of $Rounds" }
                    Write-Host "==== $($labels[$i]): $tag" -ForegroundColor Magenta
                    $e = if ($i -lt $ExeEnv.Count) { $ExeEnv[$i] } else { @{} }
                    $sub = if ($isWarmup) { Join-Path $root 'warmup' } else { $root }
                    $dir = Invoke-Run $Exe[$i] $labels[$i] $e $step $sub $Cache
                    if (-not $isWarmup) { $measured += $dir }
                    $step++
                }
            }
        }
        Write-Step "compare ($($measured.Count) runs) -> $root"
        if ($DryRun -and -not $RunDirs.Count) { Write-Host '(dry run: no runs to compare)'; break }
        New-Item -ItemType Directory -Force -Path $root | Out-Null
        [void](Invoke-Python (@((Join-Path $Here 'devreport.py'), 'compare') + $measured + @('--out', $root)))
    }

    'wpr' {
        $etl = Join-Path $OutDir ('wpr-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.etl')
        Write-Step 'Windows Performance Recorder (run these in an administrator PowerShell; this script does not elevate)'
        Write-Host '  wpr -start GeneralProfile -start GPU -filemode'
        Write-Host '  (add -start Audio when chasing crackle; reproduce the problem for 10 to 60 s)'
        Write-Host "  wpr -stop `"$etl`""
        Write-Host '  Open the .etl in Windows Performance Analyzer (wpa.exe) or GPUView (Windows Performance Toolkit).'
        Write-Host '  A trace names the user, the computer and every process running: keep it local.'
        if (Test-Admin) { Write-Host '  (this prompt is elevated)' -ForegroundColor DarkGray } else { Write-Host '  (this prompt is not elevated)' -ForegroundColor DarkGray }
    }
}
