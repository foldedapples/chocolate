# Starts the game with Chocolate. series-s.cmd and series-x.cmd run this.
# Every setting comes from options.ini (written by configure.cmd) and is
# printed with where it came from before the runner starts; the runner then
# prints its own effective settings, including every LARP_* variable.
# The title's own arguments come in CHOCOLATE_TITLE_ARGS (series-*.cmd sets
# it to what follows the script's name), split by Windows' rules.
param(
    [ValidateSet('series-s', 'series-x')]
    [string]$Console = 'series-x'
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'options.ps1')

$root = Split-Path -Parent $PSScriptRoot
$runner = Join-Path $PSScriptRoot 'chocolate.exe'
$options = Join-Path $root 'options.ini'
if (-not (Test-Path -LiteralPath $options)) {
    Write-Host 'Chocolate is not set up yet: run configure.cmd first.'
    exit 10
}
$o = Read-ChocolateOptions $options

$exe = $o['game_exe']
if (-not $exe -or -not (Test-Path -LiteralPath $exe)) {
    Write-Host "The game is not found ($exe). Run configure.cmd again."
    exit 11
}

# A folder from options.ini: environment variables expanded, and a relative
# path taken from this install's folder (not from wherever it was started).
function Use-Folder([string]$Value, [string]$Default) {
    if (-not $Value) { return (Join-Path $root $Default) }
    $path = [System.Environment]::ExpandEnvironmentVariables($Value)
    if (-not [System.IO.Path]::IsPathRooted($path)) { $path = Join-Path $root $path }
    return $path
}

# This install's own folders, so nothing is shared with CNF Larp, LarpCity
# or Darner. A LARP_CACHE_DIR / LARP_DATA_DIR already set outside wins over
# options.ini, and is reported as such.
foreach ($pair in @(@('LARP_CACHE_DIR', 'cache_dir', 'cache'), @('LARP_DATA_DIR', 'data_dir', 'data'))) {
    $var, $key, $default = $pair
    $outside = [System.Environment]::GetEnvironmentVariable($var)
    if ($outside) {
        Write-Host ("{0,-15}{1} (environment, overrides options.ini)" -f $var, $outside)
    } else {
        $dir = Use-Folder $o[$key] $default
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        [System.Environment]::SetEnvironmentVariable($var, $dir, 'Process')
        $from = if ($o[$key]) { "options.ini $key" } else { 'default' }
        Write-Host ("{0,-15}{1} ({2})" -f $var, $dir, $from)
    }
}

# Upscaler runtimes you add yourself (SETUP.txt): bin\dlss\ (NVIDIA's
# nvngx_dlss.dll) and bin\fsr\ (AMD's amd_fidelityfx_loader_dx12.dll and
# the libraries beside it). Used only when the folder is there and the
# variable is not already set outside.
foreach ($pair in @(@('LARP_DLSS_PATH', 'dlss'), @('LARP_FSR_PATH', 'fsr'))) {
    $var, $sub = $pair
    $outside = [System.Environment]::GetEnvironmentVariable($var)
    $dir = Join-Path $PSScriptRoot $sub
    if ($outside) {
        Write-Host ("{0,-15}{1} (environment)" -f $var, $outside)
    } elseif (Test-Path -LiteralPath $dir -PathType Container) {
        [System.Environment]::SetEnvironmentVariable($var, $dir, 'Process')
        Write-Host ("{0,-15}{1} (bin\{2})" -f $var, $dir, $sub)
    }
}

$runArgs = @('run', $exe, '--execute', '--console', $Console)
Write-Host ("{0,-15}{1} (script)" -f 'console', $Console)

if ($o['frame_rate']) {
    # The runner takes 1 to 1000 (LARP_FRAME_RATE, settings.ini), not only
    # the F10 menu's 30, 40 and 60.
    $fr = 0
    $want = $o['frame_rate'].Trim()
    # No cap by its name: the runner takes the word as it is.
    if ($want -ieq 'unlimited') { $fr = 'unlimited' }
    if ($fr -ne 'unlimited' -and (-not [int]::TryParse($want, [ref]$fr) -or $fr -lt 1 -or $fr -gt 1000)) {
        Write-Host "options.ini frame_rate=$($o['frame_rate']) is not a whole number from 1 to 1000 or unlimited: left to the title."
    } elseif ($env:LARP_FRAME_RATE) {
        Write-Host ("{0,-15}{1} (environment, overrides options.ini {2})" -f 'frame rate', $env:LARP_FRAME_RATE, $o['frame_rate'])
    } else {
        $env:LARP_FRAME_RATE = "$fr"
        Write-Host ("{0,-15}{1} (options.ini frame_rate)" -f 'frame rate', $fr)
    }
}
# Budgets: the runner checks the ranges and refuses a bad value with a
# message, so they are passed as they are.
if ($o['stream_budget']) {
    $runArgs += @('--stream-budget', $o['stream_budget'])
    Write-Host ("{0,-15}{1} MB (options.ini stream_budget)" -f 'stream budget', $o['stream_budget'])
}
if ($o['card_budget']) {
    $runArgs += @('--card-budget', $o['card_budget'])
    Write-Host ("{0,-15}{1} MB (options.ini card_budget)" -f 'card budget', $o['card_budget'])
}
$titleLine = $env:CHOCOLATE_TITLE_ARGS
Remove-Item Env:\CHOCOLATE_TITLE_ARGS -ErrorAction SilentlyContinue
if ($titleLine -and $titleLine.Trim()) {
    Add-Type -Namespace Chocolate -Name Shell -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern IntPtr CommandLineToArgvW(string line, out int count);
[DllImport("kernel32.dll")]
public static extern IntPtr LocalFree(IntPtr mem);
public static string[] Split(string line) {
    int n;
    IntPtr argv = CommandLineToArgvW("x " + line, out n);
    if (argv == IntPtr.Zero) { return new string[0]; }
    try {
        string[] all = new string[n > 0 ? n - 1 : 0];
        for (int i = 1; i < n; i++) { all[i - 1] = Marshal.PtrToStringUni(Marshal.ReadIntPtr(argv, i * IntPtr.Size)); }
        return all;
    } finally { LocalFree(argv); }
}
'@
    $title = @([Chocolate.Shell]::Split($titleLine))
    # A leading "--" is only the separator some people type.
    if ($title.Count -gt 0 -and $title[0] -eq '--') { $title = @($title | Select-Object -Skip 1) }
    if ($title.Count -gt 0) {
        $runArgs += @('--') + $title
        Write-Host ("{0,-15}{1} (typed after the script's name)" -f 'title args', (($title | ForEach-Object { "[$_]" }) -join ' '))
    }
}

Write-Host ''
& $runner @runArgs
exit $LASTEXITCODE
