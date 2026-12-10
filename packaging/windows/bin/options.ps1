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
