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

# Whether $Path is a folder with anything in it.
function Test-ChocolateFolderFilled([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return $false }
    return $null -ne (Get-ChildItem -LiteralPath $Path -Force | Select-Object -First 1)
}

# The previous Chocolate install beside $Root: a sibling folder with
# bin\chocolate.exe and an options.ini (so it was set up), the one whose
# options.ini changed last. Windows' "Extract All" puts each release's zip in
# a folder named after it, so an update lands beside the old install, not
# over it. $null when there is none.
function Find-ChocolatePreviousInstall([string]$Root) {
    $rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd('\')
    $parent = Split-Path -Parent $rootFull
    if (-not $parent -or -not (Test-Path -LiteralPath $parent -PathType Container)) { return $null }
    $best = $null
    foreach ($dir in Get-ChildItem -LiteralPath $parent -Directory -ErrorAction SilentlyContinue) {
        if ($dir.FullName.TrimEnd('\') -ieq $rootFull) { continue }
        $opts = Join-Path $dir.FullName 'options.ini'
        if (-not (Test-Path -LiteralPath (Join-Path $dir.FullName 'bin\chocolate.exe')) -or
            -not (Test-Path -LiteralPath $opts)) { continue }
        $time = (Get-Item -LiteralPath $opts).LastWriteTimeUtc
        if (-not $best -or $time -gt $best.Time) { $best = @{ Path = $dir.FullName; Time = $time } }
    }
    if ($best) { return $best.Path }
    return $null
}

# Total bytes of the files under $Path (0 when it is not there).
function Get-ChocolateFolderBytes([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return [int64]0 }
    $sum = (Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
    if ($sum) { return [int64]$sum }
    return [int64]0
}

# What setting up $To carries over from the install at $From: a list of
# steps, each @{ Kind; Action; Source; Target }. Only what $From kept in its
# own folder (its options.ini left cache_dir / data_dir empty) and what $To
# does not have yet:
#   options  copy  options.ini (game path, frame cap, budgets, folders)
#   data     copy  saves and settings: the old install stays usable as it was
#   mods     copy
#   cache    move  the shader and pipeline cache, so the first start of the
#                  new version does not translate and compile everything
#                  again. Moved, not copied: it is large, and on the same
#                  drive a move is a rename. Only on the same drive.
function Get-ChocolateCarryOver([string]$From, [string]$To) {
    $steps = @()
    $fromOptions = Join-Path $From 'options.ini'
    $toOptions = Join-Path $To 'options.ini'
    $old = Read-ChocolateOptions $fromOptions
    if ((Test-Path -LiteralPath $fromOptions) -and -not (Test-Path -LiteralPath $toOptions)) {
        $steps += @{ Kind = 'options'; Action = 'copy'; Source = $fromOptions; Target = $toOptions }
    }
    foreach ($pair in @(@('data', 'data_dir'), @('mods', ''), @('cache', 'cache_dir'))) {
        $sub, $key = $pair
        # Kept elsewhere by the old install: options.ini already says where.
        if ($key -and $old[$key]) { continue }
        $source = Join-Path $From $sub
        $target = Join-Path $To $sub
        if (-not (Test-ChocolateFolderFilled $source) -or (Test-ChocolateFolderFilled $target)) { continue }
        if ($sub -eq 'cache') {
            $sameDrive = [System.IO.Path]::GetPathRoot([System.IO.Path]::GetFullPath($source)) -ieq
                [System.IO.Path]::GetPathRoot([System.IO.Path]::GetFullPath($target))
            if (-not $sameDrive) { continue }
            $steps += @{ Kind = $sub; Action = 'move'; Source = $source; Target = $target }
        } else {
            $steps += @{ Kind = $sub; Action = 'copy'; Source = $source; Target = $target }
        }
    }
    return , $steps
}

# Runs the steps of Get-ChocolateCarryOver. A copy never overwrites a file
# that is there; a move needs its target absent or empty (an empty folder
# configure made is taken away first).
function Invoke-ChocolateCarryOver($Steps) {
    foreach ($step in $Steps) {
        switch ($step.Action) {
            'copy' {
                if ($step.Kind -eq 'options') {
                    Copy-Item -LiteralPath $step.Source -Destination $step.Target
                } else {
                    if (-not (Test-Path -LiteralPath $step.Target)) { New-Item -ItemType Directory -Path $step.Target | Out-Null }
                    foreach ($item in Get-ChildItem -LiteralPath $step.Source -Force) {
                        $dest = Join-Path $step.Target $item.Name
                        if (-not (Test-Path -LiteralPath $dest)) { Copy-Item -LiteralPath $item.FullName -Destination $dest -Recurse }
                    }
                }
            }
            'move' {
                if (Test-Path -LiteralPath $step.Target) {
                    if (Test-ChocolateFolderFilled $step.Target) { throw "$($step.Target) is not empty; not moved" }
                    Remove-Item -LiteralPath $step.Target
                }
                Move-Item -LiteralPath $step.Source -Destination $step.Target
            }
        }
    }
}

# Runs chocolate.exe with $Arguments and returns its exit code and the
# non-empty lines it printed on stdout (Code -1 when it does not start).
# Run through Process, not `&`: under $ErrorActionPreference = 'Stop',
# Windows PowerShell 5.1 turns any stderr line of a native program whose
# stderr is redirected into a terminating error, and chocolate.exe writes a
# note there when it falls back to Windows' own D3D12 runtime.
function Invoke-ChocolateExe([string]$Exe, [string]$Arguments) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = $Arguments
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    try { $p = [System.Diagnostics.Process]::Start($info) } catch { return @{ Code = -1; Out = @() } }
    $err = $p.StandardError.ReadToEndAsync()
    $out = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    [void]$err.Result
    return @{ Code = $p.ExitCode; Out = @($out -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object { $_.Trim() }) }
}

# The last line chocolate.exe prints for --version, or '' when it does not run.
function Get-ChocolateVersion([string]$Exe) {
    $lines = (Invoke-ChocolateExe $Exe '--version').Out
    if ($lines.Count -eq 0) { return '' }
    return $lines[-1]
}

# NVIDIA's shader heap for chocolate.exe as `chocolate nv-profile` reads it:
# the MiB it is set to, 512 when it is not set (the driver's default), or
# $null when there is no NVIDIA driver to ask.
function Get-ChocolateShaderHeap([string]$Exe) {
    $r = Invoke-ChocolateExe $Exe 'nv-profile'
    $line = @($r.Out | Where-Object { $_ -match '(^|\\)chocolate\.exe: ' }) | Select-Object -First 1
    if ($r.Code -ne 0 -or -not $line) { return $null }
    if ($line -match 'shader heap (\d+) MiB') { return [int]$Matches[1] }
    return 512
}
