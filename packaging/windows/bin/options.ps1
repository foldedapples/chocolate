# Reads and writes Chocolate's options.ini: key=value lines outside any
# section; ';' and '#' start comments. Writing changes only the key's line
# (or adds one), so comments and the other keys are kept.

function Read-ChocolateOptions([string]$Path) {
    $map = @{}
    if (-not (Test-Path -LiteralPath $Path)) { return $map }
    foreach ($line in [System.IO.File]::ReadAllLines($Path)) {
        $t = $line.Trim()
        if ($t -eq '' -or $t.StartsWith(';') -or $t.StartsWith('#') -or $t.StartsWith('[')) { continue }
        $eq = $t.IndexOf('=')
        if ($eq -lt 1) { continue }
        # The last line of a key wins, as in the runner's own settings files.
        $map[$t.Substring(0, $eq).Trim().ToLowerInvariant()] = $t.Substring($eq + 1).Trim()
    }
    return $map
}

function Set-ChocolateOption([string]$Path, [string]$Key, [string]$Value) {
    $lines = [System.Collections.Generic.List[string]]::new()
    if (Test-Path -LiteralPath $Path) { $lines.AddRange([System.IO.File]::ReadAllLines($Path)) }
    $done = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $t = $lines[$i].Trim()
        $eq = $t.IndexOf('=')
        if ($eq -ge 1 -and -not $t.StartsWith(';') -and -not $t.StartsWith('#') -and
            $t.Substring(0, $eq).Trim() -ieq $Key) {
            $lines[$i] = "$Key=$Value"
            $done = $true
        }
    }
    if (-not $done) { $lines.Add("$Key=$Value") }
    [System.IO.File]::WriteAllLines($Path, $lines, [System.Text.UTF8Encoding]::new($false))
}

# The last line chocolate.exe prints for --version, or '' when it does not
# run. Run through Process, not `&`: under $ErrorActionPreference = 'Stop',
# Windows PowerShell 5.1 turns any stderr line of a native program whose
# stderr is redirected into a terminating error, and chocolate.exe writes a
# note there when it falls back to Windows' own D3D12 runtime.
function Get-ChocolateVersion([string]$Exe) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = '--version'
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    try { $p = [System.Diagnostics.Process]::Start($info) } catch { return '' }
    $err = $p.StandardError.ReadToEndAsync()
    $out = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    [void]$err.Result
    $lines = @($out -split "`r?`n" | Where-Object { $_.Trim() })
    if ($lines.Count -eq 0) { return '' }
    return $lines[-1].Trim()
}
