<#
.SYNOPSIS
  Frame-time benchmark for Chocolate and the upstream runners (stock CNF larp,
  Darner, LarpCity v1.3.1-rc.4, VODKA v0.5.4 and v0.5.5), direct or through AmericasLauncher.

.DESCRIPTION
  Uses PresentMon (https://github.com/GameTechDev/PresentMon, 2.x CLI) to capture
  every present of the runner process. Only frames the application rendered are
  counted (PresentMon 2.x FrameType "Application"); generated frames are reported
  separately, so frame generation never inflates "rendered FPS".

  Per run it records: avg rendered FPS, p50/p95/p99 frame time, 1% low and 0.1% low
  FPS, number of frames above 50 ms, and sustained drops (any 1 s window whose
  rendered FPS is below the target). With PresentMon 2.x it also records the
  median and p99 of CPUBusy (the CPU's preparation time for the frame) and
  GPUBusy (time the GPU worked on it), which show which side bounds a run. A run passes when avg >= 40 FPS and
  p99 <= 25 ms (configurable).

  Every run writes the exact hardware, driver, display mode, runner exe hash, the
  resolved LARP_* environment and the command line next to the CSV, so each number
  can be traced to a configuration.

  Routes are played by hand: the script launches (or attaches to) the runner, waits
  for you to press Enter at the start of the route, then captures -Seconds of frames.
  Use the same save, the same start point and the same inputs every run.

.EXAMPLE
  # Warm-cache run, direct launch, three runs of the city-driving route
  .\bench.ps1 -Runner chocolate -RunnerExe 'C:\Chocolate\target\release\chocolate.exe' `
     -GameExe 'D:\My Games\Title\title.exe' -Route city-drive -Runs 3 -Seconds 90 `
     -PresentMon 'C:\Tools\PresentMon-2.3.0-x64.exe' -Preset low-1080p

.EXAMPLE
  # Cold-cache startup: the runner's shader/pipeline cache is moved aside first
  .\bench.ps1 -Runner chocolate -RunnerExe ... -GameExe ... -Route startup -ColdCache -Seconds 120

.EXAMPLE
  # Launched by AmericasLauncher: start the game there, then attach by process name
  .\bench.ps1 -Runner darner -Attach darner.exe -Route city-drive -Runs 3 -Seconds 90 -PresentMon ...
#>
[CmdletBinding(DefaultParameterSetName = 'Launch')]
param(
    [Parameter(Mandatory)][ValidateSet('chocolate', 'cnf-stock', 'darner', 'larpcity-v1.3.1-rc.4', 'vodka-v0.5.4', 'vodka-v0.5.5')]
    [string]$Runner,

    [Parameter(Mandatory, ParameterSetName = 'Launch')][string]$RunnerExe,
    [Parameter(Mandatory, ParameterSetName = 'Launch')][string]$GameExe,
    # Extra arguments after `run "<game exe>" --execute` (e.g. Series S/X options).
    [Parameter(ParameterSetName = 'Launch')][string[]]$ExtraArgs = @(),

    # Measure a process someone else started (AmericasLauncher): its image name.
    [Parameter(Mandatory, ParameterSetName = 'Attach')][string]$Attach,

    [Parameter(Mandatory)][string]$Route,
    [ValidateRange(1, 20)][int]$Runs = 3,
    [ValidateRange(10, 1800)][int]$Seconds = 90,
    [Parameter(Mandatory)][string]$PresentMon,
    [string]$OutDir = (Join-Path $PSScriptRoot 'results'),
    # Free text recorded with the run: preset, resolution, upscaler mode, quality notes.
    [string]$Preset = '',
    # Environment for the runner (e.g. @{ LARP_FRAME_RATE = '0'; LARP_UPSCALER = 'off' }).
    [hashtable]$Env = @{},
    # Move the runner's cache folder aside before each run (cold-cache startup).
    [switch]$ColdCache,
    # Do not wait for Enter; start capturing after -WarmupSeconds.
    [switch]$NoPrompt,
    [ValidateRange(0, 600)][int]$WarmupSeconds = 20,
    [double]$TargetFps = 40,
    [double]$TargetP99Ms = 25,
    [double]$SpikeMs = 50
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $PresentMon)) { throw "PresentMon not found: $PresentMon" }
if ($PSCmdlet.ParameterSetName -eq 'Launch') {
    foreach ($p in @($RunnerExe, $GameExe)) { if (-not (Test-Path -LiteralPath $p)) { throw "Not found: $p" } }
}

# Each runner's own cache root. Chocolate uses %LOCALAPPDATA%\chocolate; stock larp and
# LarpCity use %LOCALAPPDATA%\larp; Darner's is resolved from its own config code.
$CacheRoots = @{
    'chocolate'         = Join-Path $env:LOCALAPPDATA 'chocolate\cache'
    'cnf-stock'       = Join-Path $env:LOCALAPPDATA 'larp\cache'
    'larpcity-v1.3.1-rc.4' = Join-Path $env:LOCALAPPDATA 'larp\cache'
    'darner'          = Join-Path $env:LOCALAPPDATA 'darner\cache'
    # VODKA defaults to %LOCALAPPDATA%\larp too; give it its own LARP_CACHE_DIR.
    'vodka-v0.5.4'    = Join-Path $env:LOCALAPPDATA 'larp\cache'
    'vodka-v0.5.5'    = Join-Path $env:LOCALAPPDATA 'larp\cache'
}
if ($Env.ContainsKey('LARP_CACHE_DIR')) { $CacheRoots[$Runner] = $Env['LARP_CACHE_DIR'] }

function Get-SystemInfo {
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $cs = Get-CimInstance Win32_ComputerSystem
    $os = Get-CimInstance Win32_OperatingSystem
    $gpus = Get-CimInstance Win32_VideoController | ForEach-Object {
        # AdapterRAM is 32-bit and wraps above 4 GB; read the real size from the registry.
        $vram = $null
        foreach ($k in Get-ChildItem 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue) {
            $props = Get-ItemProperty $k.PSPath -ErrorAction SilentlyContinue
            if ($props -and $props.PSObject.Properties['DriverDesc'] -and $props.DriverDesc -eq $_.Name -and
                $props.PSObject.Properties['HardwareInformation.qwMemorySize']) {
                $vram = [math]::Round([double]$props.'HardwareInformation.qwMemorySize' / 1GB, 1)
            }
        }
        [ordered]@{
            name = $_.Name; driver = $_.DriverVersion; vram_gb = $vram
            mode = "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)@$($_.CurrentRefreshRate)Hz"
        }
    }
    $pf = Get-CimInstance Win32_PageFileUsage -ErrorAction SilentlyContinue | Select-Object -First 1
    [ordered]@{
        computer  = $env:COMPUTERNAME
        cpu       = $cpu.Name.Trim(); cores = $cpu.NumberOfCores; threads = $cpu.NumberOfLogicalProcessors
        ram_gb    = [math]::Round($cs.TotalPhysicalMemory / 1GB, 1)
        os        = "$($os.Caption) $($os.Version) build $($os.BuildNumber)"
        gpus      = @($gpus)
        pagefile_mb = if ($pf) { $pf.AllocatedBaseSize } else { $null }
        power_plan = ((powercfg /getactivescheme) -join ' ')
    }
}

function Get-Percentile([double[]]$sorted, [double]$p) {
    if ($sorted.Count -eq 0) { return [double]::NaN }
    $i = [math]::Min($sorted.Count - 1, [math]::Max(0, [int][math]::Ceiling($p / 100 * $sorted.Count) - 1))
    $sorted[$i]
}

function Measure-Capture([string]$csv) {
    $rows = Import-Csv -LiteralPath $csv
    if (-not $rows) { throw "PresentMon wrote no frames to $csv (wrong process name, or the game was not presenting)" }
    $cols = $rows[0].PSObject.Properties.Name
    # PresentMon 2.x: FrameTime (ms) + FrameType; 1.x: MsBetweenPresents, no FrameType.
    $ftCol = if ($cols -contains 'FrameTime') { 'FrameTime' } elseif ($cols -contains 'MsBetweenPresents') { 'MsBetweenPresents' } else { throw "No frame-time column in $csv" }
    $tCol = if ($cols -contains 'CPUStartTime') { 'CPUStartTime' } elseif ($cols -contains 'TimeInSeconds') { 'TimeInSeconds' } else { $null }
    $app = $rows
    $generated = 0
    if ($cols -contains 'FrameType') {
        $app = @($rows | Where-Object { $_.FrameType -in @('Application', 'NotSet', 'Unspecified', '') })
        $generated = $rows.Count - $app.Count
    }
    $ft = [double[]]@($app | ForEach-Object { [double]$_.$ftCol } | Where-Object { $_ -gt 0 })
    $sorted = [double[]]($ft | Sort-Object)
    $total = ($ft | Measure-Object -Sum).Sum
    $avgFps = if ($total -gt 0) { 1000 * $ft.Count / $total } else { 0 }

    # 1% / 0.1% low: average FPS of the slowest 1% / 0.1% of frames.
    $desc = [double[]]($ft | Sort-Object -Descending)
    $n1 = [math]::Max(1, [int][math]::Floor($ft.Count * 0.01))
    $n01 = [math]::Max(1, [int][math]::Floor($ft.Count * 0.001))
    $low1 = 1000 / (($desc[0..($n1 - 1)] | Measure-Object -Average).Average)
    $low01 = 1000 / (($desc[0..($n01 - 1)] | Measure-Object -Average).Average)

    # Sustained drops: consecutive 1 s windows below target FPS.
    $drops = @(); $acc = 0.0; $frames = 0; $sec = 0; $below = 0
    foreach ($f in $ft) {
        $acc += $f; $frames++
        if ($acc -ge 1000) {
            $fps = 1000 * $frames / $acc
            if ($fps -lt $TargetFps) { $below++ } elseif ($below -gt 0) { $drops += [ordered]@{ end_s = $sec; seconds = $below }; $below = 0 }
            $sec++; $acc = 0; $frames = 0
        }
    }
    if ($below -gt 0) { $drops += [ordered]@{ end_s = $sec; seconds = $below } }

    $p99 = Get-Percentile $sorted 99
    # PresentMon 2.x per-frame CPU preparation and GPU work (ms), rendered frames only.
    $busy = { param($col) if ($cols -contains $col) { [double[]](@($app | ForEach-Object { [double]$_.$col } | Where-Object { $_ -ge 0 }) | Sort-Object) } else { $null } }
    $cpuBusy = & $busy 'CPUBusy'
    $gpuBusy = & $busy 'GPUBusy'
    $pct = { param($v, $p) if ($v) { [math]::Round((Get-Percentile $v $p), 2) } else { $null } }
    [ordered]@{
        frames_rendered   = $ft.Count
        frames_generated  = $generated
        seconds           = [math]::Round($total / 1000, 1)
        avg_fps           = [math]::Round($avgFps, 1)
        p50_ms            = [math]::Round((Get-Percentile $sorted 50), 2)
        p95_ms            = [math]::Round((Get-Percentile $sorted 95), 2)
        p99_ms            = [math]::Round($p99, 2)
        max_ms            = [math]::Round($sorted[-1], 2)
        low1_fps          = [math]::Round($low1, 1)
        low01_fps         = [math]::Round($low01, 1)
        spikes_over_50ms  = @($ft | Where-Object { $_ -gt $SpikeMs }).Count
        cpu_busy_p50_ms   = & $pct $cpuBusy 50
        cpu_busy_p99_ms   = & $pct $cpuBusy 99
        gpu_busy_p50_ms   = & $pct $gpuBusy 50
        gpu_busy_p99_ms   = & $pct $gpuBusy 99
        sustained_drops   = $drops
        pass              = ($avgFps -ge $TargetFps -and $p99 -le $TargetP99Ms)
    }
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$runDir = Join-Path $OutDir "$Runner\$Route\$stamp"
New-Item -ItemType Directory -Force -Path $runDir | Out-Null

$exeHash = $null; $procName = $null
if ($PSCmdlet.ParameterSetName -eq 'Launch') {
    $exeHash = (Get-FileHash -LiteralPath $RunnerExe -Algorithm SHA256).Hash
    $procName = [IO.Path]::GetFileName($RunnerExe)
} else {
    $procName = if ($Attach -like '*.exe') { $Attach } else { "$Attach.exe" }
}

$meta = [ordered]@{
    runner = $Runner; route = $Route; preset = $Preset; mode = $PSCmdlet.ParameterSetName
    cold_cache = [bool]$ColdCache; runs = $Runs; seconds = $Seconds
    runner_exe = $RunnerExe; runner_sha256 = $exeHash; game_exe = $GameExe; extra_args = $ExtraArgs
    env = $Env; target = [ordered]@{ avg_fps = $TargetFps; p99_ms = $TargetP99Ms; spike_ms = $SpikeMs }
    system = Get-SystemInfo
    presentmon = $PresentMon
}
$meta | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $runDir 'meta.json')

# Chocolate's window before the game waits for a key: benchmark runs start without it. A
# Chocolate built before the window has no --no-prelaunch, so the runner is asked first.
$NoPrelaunch = @()
if ($Runner -eq 'chocolate' -and $PSCmdlet.ParameterSetName -eq 'Launch') {
    if ((Test-Path -LiteralPath $RunnerExe -PathType Leaf) -and ((& $RunnerExe run --help | Out-String) -match '--no-prelaunch')) { $NoPrelaunch = @('--no-prelaunch') }
}

$results = @()
for ($i = 1; $i -le $Runs; $i++) {
    Write-Host "== $Runner / $Route : run $i of $Runs" -ForegroundColor Cyan
    $proc = $null
    if ($PSCmdlet.ParameterSetName -eq 'Launch') {
        if ($ColdCache -and (Test-Path -LiteralPath $CacheRoots[$Runner])) {
            $aside = "$($CacheRoots[$Runner]).bench-aside-$stamp-$i"
            Move-Item -LiteralPath $CacheRoots[$Runner] -Destination $aside
            Write-Host "   cache moved aside to $aside (restore it by hand if you want it back)"
        }
        $saved = @{}
        foreach ($k in $Env.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, [string]$Env[$k]) }
        $argList = @('run', "`"$GameExe`"", '--execute') + $NoPrelaunch + $ExtraArgs
        $log = Join-Path $runDir "run$i-runner.log"
        $proc = Start-Process -FilePath $RunnerExe -ArgumentList $argList -WorkingDirectory (Split-Path -LiteralPath $GameExe) `
            -RedirectStandardError $log -RedirectStandardOutput "$log.out" -PassThru
        foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) }
    } else {
        Write-Host "   waiting for $procName (start the game from AmericasLauncher now)..."
        while (-not ($proc = Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($procName)) -ErrorAction SilentlyContinue | Select-Object -First 1)) { Start-Sleep -Milliseconds 500 }
        $cmdline = (Get-CimInstance Win32_Process -Filter "ProcessId=$($proc.Id)").CommandLine
        Set-Content -Encoding utf8 (Join-Path $runDir "run$i-attached-cmdline.txt") $cmdline
    }

    if ($NoPrompt) { Start-Sleep -Seconds $WarmupSeconds }
    else { Read-Host "   Get to the start of route '$Route', then press Enter to capture $Seconds s" | Out-Null }

    $csv = Join-Path $runDir "run$i.csv"
    # The card's memory in use by the process, sampled each second while PresentMon
    # captures: the sum over adapters of the "GPU Process Memory" counter's
    # Dedicated Usage. The counter names are English-only; elsewhere this is empty.
    $vramJob = Start-Job -ArgumentList $proc.Id, $Seconds -ScriptBlock {
        param($id, $secs)
        $peak = 0.0
        $end = (Get-Date).AddSeconds($secs)
        while ((Get-Date) -lt $end) {
            try {
                $samples = (Get-Counter "\GPU Process Memory(pid_${id}_*)\Dedicated Usage" -ErrorAction Stop).CounterSamples
                $sum = ($samples | Measure-Object -Property CookedValue -Sum).Sum
                if ($sum -gt $peak) { $peak = $sum }
            } catch { }
            Start-Sleep -Seconds 1
        }
        $peak
    }
    & $PresentMon --process_id $proc.Id --output_file $csv --timed $Seconds --terminate_after_timed --no_console_stats --stop_existing_session | Out-Null
    $vramPeak = [double](Receive-Job -Job $vramJob -Wait -AutoRemoveJob | Select-Object -Last 1)
    $m = Measure-Capture $csv
    $m['run'] = $i
    # The process's peak working set since it started (Windows keeps it), and the card memory peak.
    $proc.Refresh()
    $m['peak_ram_gb'] = if (-not $proc.HasExited) { [math]::Round($proc.PeakWorkingSet64 / 1GB, 2) } else { $null }
    $m['peak_vram_gb'] = if ($vramPeak -gt 0) { [math]::Round($vramPeak / 1GB, 2) } else { $null }
    $results += [pscustomobject]$m
    $verdict = if ($m.pass) { 'PASS' } else { 'MISS' }
    Write-Host ("   {0}: avg {1} fps, p99 {2} ms, 1% low {3} fps, >50ms x{4}, generated frames {5}, CPU busy p50 {6} ms, GPU busy p50 {7} ms, peak RAM {8} GB, peak VRAM {9} GB" -f $verdict, $m.avg_fps, $m.p99_ms, $m.low1_fps, $m.spikes_over_50ms, $m.frames_generated, $m.cpu_busy_p50_ms, $m.gpu_busy_p50_ms, $m.peak_ram_gb, $m.peak_vram_gb)

    if ($PSCmdlet.ParameterSetName -eq 'Launch' -and -not $proc.HasExited) {
        if ($NoPrompt -or (Read-Host '   Stop the runner now? [Y/n]') -ne 'n') { Stop-Process -Id $proc.Id; $proc.WaitForExit(15000) | Out-Null }
        if ($proc.HasExited) { Add-Content (Join-Path $runDir 'exit-codes.txt') "run$i exit=$($proc.ExitCode)" }
    }
}

$results | Select-Object run, avg_fps, p50_ms, p95_ms, p99_ms, max_ms, low1_fps, low01_fps, spikes_over_50ms, cpu_busy_p50_ms, cpu_busy_p99_ms, gpu_busy_p50_ms, gpu_busy_p99_ms, peak_ram_gb, peak_vram_gb, frames_rendered, frames_generated, pass |
    Export-Csv -NoTypeInformation -Encoding utf8 (Join-Path $runDir 'summary.csv')
$results | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $runDir 'summary.json')
$allPass = -not ($results | Where-Object { -not $_.pass })
Write-Host ("== {0} / {1}: {2} of {3} runs pass (avg >= {4} fps, p99 <= {5} ms). Results: {6}" -f $Runner, $Route, @($results | Where-Object pass).Count, $Runs, $TargetFps, $TargetP99Ms, $runDir) -ForegroundColor ($(if ($allPass) { 'Green' } else { 'Yellow' }))
