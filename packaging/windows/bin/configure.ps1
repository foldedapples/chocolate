# Chocolate setup. configure.cmd runs this; AmericasLauncher runs it directly
# with -GameDir. It only adds: options.ini is created once and afterwards only
# its game_exe line is changed; data\ (saves, settings), mods\ and cache\ are
# never touched beyond being created.
param(
    # The folder of your own copy of the game, or its .exe.
    [string]$GameDir
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'options.ps1')

$root = Split-Path -Parent $PSScriptRoot
Write-Host "Chocolate setup in $root"

if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'chocolate.exe'))) {
    Write-Host 'ERROR: bin\chocolate.exe is missing. Extract the whole zip again.'
    exit 2
}

# chocolate.exe imports the Visual C++ 2015-2022 runtime (x64); without it
# Windows refuses to start it ("VCRUNTIME140.dll was not found").
$sys = [System.Environment]::GetFolderPath('System')
$vc = @('vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll') | Where-Object { -not (Test-Path -LiteralPath (Join-Path $sys $_)) }
if ($vc) {
    Write-Host "WARNING: the Visual C++ 2015-2022 x64 runtime is missing ($($vc -join ', ')); chocolate.exe will not start."
    Write-Host '         Install it from https://aka.ms/vs/17/release/vc_redist.x64.exe and run configure.cmd again.'
}

# The exe must be the build BUILD.txt names: a partly extracted update can
# leave an old exe beside new scripts. (Not checkable while the exe cannot
# start for want of the Visual C++ runtime.)
$buildTxt = Join-Path $root 'BUILD.txt'
if ((Test-Path -LiteralPath $buildTxt) -and -not $vc) {
    $want = (Select-String -LiteralPath $buildTxt -Pattern '^build-id (\S+)' | Select-Object -First 1)
    $said = Get-ChocolateVersion (Join-Path $PSScriptRoot 'chocolate.exe')
    if ($want -and $said -notmatch "\(build $([regex]::Escape($want.Matches[0].Groups[1].Value))\)$") {
        Write-Host "ERROR: bin\chocolate.exe ($said) is not the build BUILD.txt names ($($want.Matches[0].Groups[1].Value)). Extract the whole zip again."
        exit 6
    }
    Write-Host "Build: $said"
}

# Settings: created from the defaults only when there are none yet.
$options = Join-Path $root 'options.ini'
if (-not (Test-Path -LiteralPath $options)) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'options.default.ini') -Destination $options
    Write-Host 'Created options.ini with the defaults.'
} else {
    Write-Host 'Kept your options.ini.'
}

foreach ($dir in 'data', 'mods', 'cache') {
    $path = Join-Path $root $dir
    if (-not (Test-Path -LiteralPath $path)) { New-Item -ItemType Directory -Path $path | Out-Null }
}

$current = (Read-ChocolateOptions $options)['game_exe']
if (-not $GameDir) {
    if ($current) { Write-Host "Game now: $current" }
    $GameDir = Read-Host 'Game folder (the folder of your own copy of the game; Enter keeps the current one)'
    if (-not $GameDir -and $current) { $GameDir = $current }
}
$GameDir = $GameDir.Trim().Trim('"')
if (-not $GameDir) {
    Write-Host 'ERROR: no game folder given.'
    exit 3
}
if (-not (Test-Path -LiteralPath $GameDir)) {
    Write-Host "ERROR: $GameDir does not exist."
    exit 3
}

$item = Get-Item -LiteralPath $GameDir
if (-not $item.PSIsContainer) {
    $exe = $item.FullName
} else {
    # The title's executable: the .exe files in the folder (then one level
    # down), leaving out installers, uninstallers and crash reporters.
    $skip = '(?i)(setup|unins|crash|report|redist|vc_?redist|dxsetup|launcher|helper|chocolate|larp|darner)'
    $all = @(Get-ChildItem -LiteralPath $item.FullName -Filter *.exe -File)
    if ($all.Count -eq 0) { $all = @(Get-ChildItem -LiteralPath $item.FullName -Filter *.exe -File -Recurse -Depth 1) }
    $found = @($all | Where-Object { $_.Name -notmatch $skip })
    # Nothing left after the filter: offer every .exe rather than none.
    if ($found.Count -eq 0) { $found = $all }
    if ($found.Count -eq 0) {
        Write-Host "ERROR: no game .exe in $($item.FullName). Pick the folder that holds the game's executable."
        exit 4
    }
    if ($found.Count -eq 1) {
        $exe = $found[0].FullName
    } else {
        $found = @($found | Sort-Object Length -Descending)
        for ($i = 0; $i -lt $found.Count; $i++) {
            Write-Host ("  {0}) {1} ({2:N0} MB)" -f ($i + 1), $found[$i].FullName, ($found[$i].Length / 1MB))
        }
        $pick = Read-Host "Which one is the game? (1-$($found.Count), Enter = 1)"
        if (-not $pick) { $pick = '1' }
        $n = 0
        if (-not [int]::TryParse($pick, [ref]$n) -or $n -lt 1 -or $n -gt $found.Count) {
            Write-Host "ERROR: $pick is not a number from 1 to $($found.Count)."
            exit 5
        }
        $exe = $found[$n - 1].FullName
    }
}

Set-ChocolateOption $options 'game_exe' $exe
Write-Host "Game: $exe"

# What is optional and where it goes.
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'shader-replace'))) {
    Write-Host 'WARNING: bin\shader-replace is missing; the runner stops at start without it. Extract the whole zip again.'
}
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'SDL3.dll'))) {
    Write-Host 'Note: no bin\SDL3.dll: keyboard, mouse and Xbox (XInput) controllers work; SDL3.dll adds other pads. See SETUP.txt.'
}
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'D3D12\D3D12Core.dll'))) {
    Write-Host "WARNING: no bin\D3D12\D3D12Core.dll (Microsoft's D3D12 Agility SDK 1.620). The game then runs on"
    Write-Host "         Windows' own Direct3D 12 runtime, which can stop the game with a device removal. Extract the"
    Write-Host '         whole zip again, or see SETUP.txt.'
}
Write-Host ''
Write-Host 'Done. Start the game with series-x.cmd or series-s.cmd.'
exit 0
