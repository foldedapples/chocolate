# Starts the game with chocolate-next. series-s.cmd and series-x.cmd run this;
# zip-logs.cmd runs it with -ZipLogs.
#
# chocolate-next keeps everything of its own under %LOCALAPPDATA%\chocolate-next
# (data\ with the saves and settings.ini, cache\, logs\, packs\), so it never
# reads or writes a Chocolate install's data\ or %LOCALAPPDATA%\chocolate.
# LARP_DATA_DIR and LARP_CACHE_DIR set outside are replaced for this run, for
# the same reason.
#
# The game's exe: the first argument when it names an .exe that exists (kept
# in game-path.txt beside this package's series-*.cmd for the next start),
# else the one in game-path.txt. Everything after it goes to the title. The
# arguments come in CHOCOLATE_NEXT_ARGS (series-*.cmd sets it to what
# follows the script's name), split by Windows' rules.
#
# The runner's output goes to the window and to logs\chocolate-next-<time>.log.
param(
    [ValidateSet('series-s', 'series-x')]
    [string]$Console = 'series-x',
    [switch]$ZipLogs
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$runner = Join-Path $PSScriptRoot 'chocolate-next.exe'
if (-not $env:LOCALAPPDATA) { Write-Host 'LOCALAPPDATA is not set: no folder for chocolate-next''s files.'; exit 13 }
$own = Join-Path $env:LOCALAPPDATA 'chocolate-next'
$data = Join-Path $own 'data'
$cache = Join-Path $own 'cache'
$logs = Join-Path $own 'logs'

if ($ZipLogs) {
    # The logs, crash and stall notes, settings and bindings; never the saves
    # (data\<title id>\storage) or the caches.
    $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
    $stage = Join-Path $own "zip-logs-$stamp"
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    $picked = @()
    if (Test-Path -LiteralPath $logs) {
        $picked += @(Get-ChildItem -LiteralPath $logs -Filter '*.log' -File | Sort-Object LastWriteTime -Descending | Select-Object -First 5)
    }
    if (Test-Path -LiteralPath $data) {
        $picked += @(Get-ChildItem -LiteralPath $data -Filter 'stalls.log' -File)
        foreach ($title in Get-ChildItem -LiteralPath $data -Directory) {
            foreach ($n in 'crashes.log', 'settings.ini') {
                $f = Join-Path $title.FullName $n
                if (Test-Path -LiteralPath $f -PathType Leaf) { $picked += Get-Item -LiteralPath $f }
            }
        }
    }
    foreach ($n in 'BUILD.txt', 'bindings.ini') {
        $f = Join-Path $root $n
        if (Test-Path -LiteralPath $f -PathType Leaf) { $picked += Get-Item -LiteralPath $f }
    }
    $i = 0
    foreach ($f in $picked) {
        # Two titles' settings.ini must not overwrite each other.
        $i++
        Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $stage ("{0:D2}-{1}" -f $i, $f.Name))
    }
    $zip = Join-Path $own "chocolate-next-logs-$stamp.zip"
    if ($picked.Count -eq 0) { Write-Host "No logs yet in $own."; Remove-Item -Recurse -Force $stage; exit 1 }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    Remove-Item -Recurse -Force $stage
    Write-Host "Wrote $zip ($($picked.Count) files):"
    foreach ($f in $picked) { Write-Host "  $($f.FullName)" }
    exit 0
}

# Never started from inside a Chocolate install: its bindings.ini and
# folders would then be shared.
if ((Test-Path -LiteralPath (Join-Path $root 'configure.cmd')) -or (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'chocolate.exe'))) {
    Write-Host "This folder ($root) holds a Chocolate install. Extract chocolate-next into a folder of its own."
    exit 14
}
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'D3D12\D3D12Core.dll'))) {
    Write-Host 'The Direct3D 12 Agility runtime is not installed (bin\D3D12\). Run: runtimes.cmd -Action All'
    exit 12
}

# Its own folders, whatever is set outside.
foreach ($pair in @(@('LARP_DATA_DIR', $data), @('LARP_CACHE_DIR', $cache))) {
    $var, $dir = $pair
    $outside = [System.Environment]::GetEnvironmentVariable($var)
    if ($outside -and $outside -ne $dir) { Write-Host ("{0,-15}{1} (set outside: not used, chocolate-next keeps its own)" -f $var, $outside) }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    [System.Environment]::SetEnvironmentVariable($var, $dir, 'Process')
    Write-Host ("{0,-15}{1}" -f $var, $dir)
}
New-Item -ItemType Directory -Force -Path $logs | Out-Null

# Upscaler runtimes runtimes.cmd installed: bin\dlss\ and bin\fsr\ (bin\streamline\
# is found beside the exe without a variable). A value set outside wins.
foreach ($pair in @(@('LARP_DLSS_PATH', 'dlss'), @('LARP_FSR_PATH', 'fsr'))) {
    $var, $sub = $pair
    $outside = [System.Environment]::GetEnvironmentVariable($var)
    $dir = Join-Path $PSScriptRoot $sub
    if ($outside) {
        Write-Host ("{0,-15}{1} (environment)" -f $var, $outside)
    } elseif (Test-Path -LiteralPath $dir -PathType Container) {
        [System.Environment]::SetEnvironmentVariable($var, $dir, 'Process')
        Write-Host ("{0,-15}{1}" -f $var, $dir)
    }
}

# The arguments, split as Windows splits a command line.
$line = $env:CHOCOLATE_NEXT_ARGS
Remove-Item Env:\CHOCOLATE_NEXT_ARGS -ErrorAction SilentlyContinue
$given = @()
if ($line -and $line.Trim()) {
    Add-Type -Namespace ChocolateNext -Name Shell -MemberDefinition @'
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
    $given = @([ChocolateNext.Shell]::Split($line))
}

$remembered = Join-Path $root 'game-path.txt'
$exe = $null
if ($given.Count -gt 0 -and $given[0] -match '\.exe$' -and (Test-Path -LiteralPath $given[0] -PathType Leaf)) {
    $exe = (Resolve-Path -LiteralPath $given[0]).ProviderPath
    $given = @($given | Select-Object -Skip 1)
    [System.IO.File]::WriteAllText($remembered, $exe, [System.Text.UTF8Encoding]::new($false))
} elseif (Test-Path -LiteralPath $remembered) {
    $exe = (Get-Content -LiteralPath $remembered -TotalCount 1).Trim()
}
if (-not $exe -or -not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    Write-Host 'Name the game''s exe once; it is remembered in game-path.txt:'
    Write-Host '  series-x.cmd "D:\Games\Title\game_scarlett_master.exe"'
    exit 11
}
Write-Host ("{0,-15}{1}" -f 'game', $exe)
Write-Host ("{0,-15}{1}" -f 'console', $Console)

$runArgs = @('run', $exe, '--execute', '--console', $Console)
# A leading "--" is only the separator some people type.
if ($given.Count -gt 0 -and $given[0] -eq '--') { $given = @($given | Select-Object -Skip 1) }
if ($given.Count -gt 0) {
    $runArgs += @('--') + $given
    Write-Host ("{0,-15}{1}" -f 'title args', (($given | ForEach-Object { "[$_]" }) -join ' '))
}

$log = Join-Path $logs ("chocolate-next-{0}-{1}.log" -f (Get-Date).ToString('yyyyMMdd-HHmmss'), $Console)
Write-Host ("{0,-15}{1}" -f 'log', $log)
Write-Host ''

# The runner writes UTF-8; its log lines come on stderr. Both go to the
# window and the log, line by line, so a crash keeps what came before it.
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$writer = [System.IO.StreamWriter]::new($log, $false, [System.Text.UTF8Encoding]::new($false))
$writer.AutoFlush = $true
$ErrorActionPreference = 'Continue'
try {
    & $runner @runArgs 2>&1 | ForEach-Object {
        $text = "$_"
        Write-Host $text
        $writer.WriteLine($text)
    }
    $code = $LASTEXITCODE
} finally {
    $writer.Dispose()
}
Write-Host ''
Write-Host "Log: $log (zip-logs.cmd packs it with the crash notes)"
exit $code
