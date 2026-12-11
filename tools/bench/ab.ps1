<#
.SYNOPSIS
  Alternating A/B benchmark of two Chocolate builds, or one build with two sets of
  variables, on one route. Runs bench.ps1 one run at a time in the order
  A B B A A B ..., so drift over a session (heat, background work, the cache
  warming) falls on both sides alike, then prints the median of each side.

.DESCRIPTION
  Each side keeps its own pipeline cache (LARP_CACHE_DIR under -OutDir, unless
  -AEnv / -BEnv set one), so a build whose cache key differs is never measured
  cold against a warm one. The data folder (settings.ini, saves) is shared: both
  sides play the same save with the same settings.

  -WarmupRounds runs (default 1) per side are played first and discarded: they
  fill each side's cache. Use the same save, start point and inputs every run.

.EXAMPLE
  # Starting build against the patched build, city driving, 3 rounds
  .\ab.ps1 -AExe C:\src\chocolate-base\target\release\chocolate.exe -ALabel base `
     -BExe C:\src\chocolate\target\release\chocolate.exe -BLabel patched `
     -GameExe 'E:\Games\Grand Theft Auto VI\GTA6.exe' -Route city-drive -Seconds 90 `
     -PresentMon C:\Tools\PresentMon-2.3.0-x64.exe -Preset '2560x1440, DLSS Quality, FG off' `
     -Env @{ LARP_FRAME_RATE = '1000' }

.EXAMPLE
  # One build, a switch off (A) and on (B)
  .\ab.ps1 -AExe $exe -BExe $exe -ALabel keep -BLabel flush -BEnv @{ LARP_DENORMALS = 'flush' } ...
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$AExe,
    [Parameter(Mandatory)][string]$BExe,
    [string]$ALabel = 'A',
    [string]$BLabel = 'B',
    [Parameter(Mandatory)][string]$GameExe,
    [Parameter(Mandatory)][string]$Route,
    [ValidateRange(1, 20)][int]$Rounds = 3,
    [ValidateRange(0, 5)][int]$WarmupRounds = 1,
    [ValidateRange(10, 1800)][int]$Seconds = 90,
    [Parameter(Mandatory)][string]$PresentMon,
    [string]$Preset = '',
    # Variables for both sides, then each side's own (they win over -Env).
    [hashtable]$Env = @{},
    [hashtable]$AEnv = @{},
    [hashtable]$BEnv = @{},
    [string[]]$ExtraArgs = @(),
    [string]$OutDir = (Join-Path $PSScriptRoot 'results\ab'),
    [switch]$NoPrompt,
    [ValidateRange(0, 600)][int]$WarmupSeconds = 20,
    [double]$TargetFps = 40,
    [double]$TargetP99Ms = 25
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($ALabel -eq $BLabel) { throw "-ALabel and -BLabel must differ (they name the result folders)" }
$bench = Join-Path $PSScriptRoot 'bench.ps1'
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$root = Join-Path $OutDir "$Route\$stamp"

$sides = @(
    @{ label = $ALabel; exe = $AExe; env = $AEnv },
    @{ label = $BLabel; exe = $BExe; env = $BEnv }
)
foreach ($side in $sides) {
    $e = @{}
    foreach ($k in $Env.Keys) { $e[$k] = $Env[$k] }
    foreach ($k in $side.env.Keys) { $e[$k] = $side.env[$k] }
    if (-not $e.ContainsKey('LARP_CACHE_DIR')) { $e['LARP_CACHE_DIR'] = Join-Path $OutDir "cache\$($side.label)" }
    $side.env = $e
}

# A B, B A, A B, ...: each round flips the order of the one before.
$order = @()
for ($r = 0; $r -lt $WarmupRounds + $Rounds; $r++) {
    $pair = if ($r % 2 -eq 0) { @(0, 1) } else { @(1, 0) }
    foreach ($i in $pair) { $order += , @($r, $i) }
}

$rows = @()
foreach ($step in $order) {
    $round = $step[0]; $side = $sides[$step[1]]
    $warm = $round -lt $WarmupRounds
    $tag = if ($warm) { "warm-up $($round + 1)" } else { "round $($round - $WarmupRounds + 1) of $Rounds" }
    Write-Host "==== $($side.label): $tag" -ForegroundColor Magenta
    $out = Join-Path $root $side.label
    $splat = @{
        Runner = 'chocolate'; RunnerExe = $side.exe; GameExe = $GameExe; Route = $Route; Runs = 1
        Seconds = $Seconds; PresentMon = $PresentMon; OutDir = $out; Preset = "$Preset [$($side.label)]"
        Env = $side.env; ExtraArgs = $ExtraArgs; WarmupSeconds = $WarmupSeconds
        TargetFps = $TargetFps; TargetP99Ms = $TargetP99Ms
    }
    if ($NoPrompt) { $splat["NoPrompt"] = $true }
    & $bench @splat
    $summary = Get-ChildItem -LiteralPath (Join-Path $out "chocolate\$Route") -Directory |
        Sort-Object Name | Select-Object -Last 1 | ForEach-Object { Join-Path $_.FullName 'summary.json' }
    $result = @(Get-Content -Raw -LiteralPath $summary | ConvertFrom-Json)[0]
    $result | Add-Member -NotePropertyName side -NotePropertyValue $side.label
    $result | Add-Member -NotePropertyName warmup -NotePropertyValue $warm
    $rows += $result
}

function Get-Median([object[]]$values) {
    $v = [double[]]@($values | Where-Object { $null -ne $_ } | ForEach-Object { [double]$_ } | Sort-Object)
    if ($v.Count -eq 0) { return $null }
    $mid = [int][math]::Floor($v.Count / 2)
    if ($v.Count % 2) { $v[$mid] } else { ($v[$mid - 1] + $v[$mid]) / 2 }
}

$measured = @($rows | Where-Object { -not $_.warmup })
$rows | Select-Object side, warmup, avg_fps, p99_ms, low1_fps, low01_fps, spikes_over_50ms, cpu_busy_p50_ms, gpu_busy_p50_ms, peak_ram_gb, peak_vram_gb, pass |
    Export-Csv -NoTypeInformation -Encoding utf8 (Join-Path $root 'ab-runs.csv')

$metrics = 'avg_fps', 'low1_fps', 'p99_ms', 'spikes_over_50ms', 'cpu_busy_p50_ms', 'cpu_busy_p99_ms', 'gpu_busy_p50_ms', 'gpu_busy_p99_ms', 'peak_ram_gb', 'peak_vram_gb'
$table = foreach ($name in $metrics) {
    $a = Get-Median @($measured | Where-Object side -eq $ALabel | ForEach-Object { $_.$name })
    $b = Get-Median @($measured | Where-Object side -eq $BLabel | ForEach-Object { $_.$name })
    $delta = if ($null -ne $a -and $null -ne $b -and $a -ne 0) { '{0:+0.0;-0.0;0.0}%' -f (100 * ($b - $a) / $a) } else { '' }
    [pscustomobject]@{ metric = $name; $ALabel = $a; $BLabel = $b; change = $delta }
}
$table | Export-Csv -NoTypeInformation -Encoding utf8 (Join-Path $root 'ab-medians.csv')
Write-Host "==== $Route, medians of $Rounds rounds ($WarmupRounds warm-up round(s) left out)" -ForegroundColor Cyan
$table | Format-Table -AutoSize | Out-Host
foreach ($label in $ALabel, $BLabel) {
    $n = @($measured | Where-Object { $_.side -eq $label -and $_.pass }).Count
    Write-Host ("{0}: {1} of {2} runs pass (avg >= {3} fps, p99 <= {4} ms)" -f $label, $n, $Rounds, $TargetFps, $TargetP99Ms)
}
Write-Host "Results: $root"
