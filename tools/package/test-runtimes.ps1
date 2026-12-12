# Tests packaging\windows\bin\runtimes.ps1 as runtimes.cmd and the F11
# Runtimes page start it: Windows PowerShell 5.1, -File, no -Manifest. Only
# the status is asked for: nothing is downloaded or installed. Exit code 0
# when every check passes.
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\package\test-runtimes.ps1

$ErrorActionPreference = 'Stop'
$script = (Resolve-Path (Join-Path $PSScriptRoot '..\..\packaging\windows\bin\runtimes.ps1')).Path
$ids = @((Get-Content -LiteralPath (Join-Path (Split-Path -Parent $script) 'runtimes.json') -Raw -Encoding UTF8 | ConvertFrom-Json).components | ForEach-Object { $_.id })

$failed = 0
function Check([bool]$Ok, [string]$What) {
    if ($Ok) { Write-Host "ok    $What" } else { Write-Host "FAIL  $What"; $script:failed++ }
}

# The status as JSON, from a working folder that is not the script's, so a
# default that leans on the current folder shows.
function Get-Status([string[]]$Arguments) {
    # The script's errors are output to check, not this test's own.
    $ErrorActionPreference = 'Continue'
    Push-Location ([System.IO.Path]::GetTempPath())
    try {
        $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -Json -Gpu nvidia @Arguments 2>&1
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    $states = $null
    try { $states = ($out | Out-String) | ConvertFrom-Json } catch { }
    return @{ Code = $code; States = @($states); Text = ($out | Out-String) }
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("chocolate-runtimes-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    # The F11 page names the destination and leaves the manifest to the
    # script: it is found beside the script.
    $r = Get-Status @('-Destination', $tmp)
    Check ($r.Code -eq 0) "-Destination alone: exit 0 (got $($r.Code)) $($r.Text.Trim() -replace '\s+', ' ')"
    Check (($r.States | ForEach-Object { $_.Id }) -join ',' -eq ($ids -join ',')) 'every runtime of runtimes.json is listed'
    Check (@($r.States | Where-Object { $_.State -eq 'Installed' }).Count -eq 0) 'an empty folder has none installed'

    # runtimes.cmd passes neither: the destination is the script's own folder.
    $r = Get-Status @()
    Check ($r.Code -eq 0) "no -Destination, no -Manifest: exit 0 (got $($r.Code))"
    Check ($r.States.Count -eq $ids.Count) 'the status of the script''s own folder is listed'
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failed) { Write-Host "$failed check(s) failed"; exit 1 }
Write-Host 'all checks passed'
