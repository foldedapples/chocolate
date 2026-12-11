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

# A first setup beside an earlier Chocolate (a newer zip extracted to a
# folder of its own): offer to carry over its settings, saves, mods and
# shader cache, so the update neither loses them nor builds every pipeline
# again. Asked only when someone is there to answer (no -GameDir given).
$options = Join-Path $root 'options.ini'
if (-not (Test-Path -LiteralPath $options)) {
    $previous = Find-ChocolatePreviousInstall $root
    if ($previous) {
        $steps = Get-ChocolateCarryOver $previous $root
        if ($steps.Count -gt 0) {
            Write-Host "Found an earlier Chocolate in $previous."
            foreach ($step in $steps) {
                $size = if ($step.Kind -eq 'options') { '' } else { ' ({0:N1} GB)' -f ((Get-ChocolateFolderBytes $step.Source) / 1GB) }
                $what = switch ($step.Kind) {
                    'options' { 'options.ini (game path and options)' }
                    'data' { 'data\ (saves and settings)' }
                    'mods' { 'mods\' }
                    'cache' { 'cache\ (shader cache: the first start skips rebuilding it)' }
                }
                $verb = if ($step.Action -eq 'move') { 'move' } else { 'copy' }
                Write-Host ("  {0,-5} {1}{2}" -f $verb, $what, $size)
            }
            if ($GameDir) {
                Write-Host '  Not carried over (started with -GameDir). Run configure.cmd yourself to carry them over.'
            } else {
                Write-Host '  Copies leave the earlier install as it was. The moved cache is rebuilt if you start the earlier version again.'
                $answer = Read-Host 'Carry these over? (Y/n)'
                if ($answer.Trim() -notmatch '^(?i)(n|no)$') {
                    try {
                        Invoke-ChocolateCarryOver $steps
                        Write-Host 'Carried over.'
                    } catch {
                        Write-Host "WARNING: carrying over stopped: $($_.Exception.Message). What was copied stays; nothing was deleted."
                    }
                }
            }
        }
    }
}

# Settings: created from the defaults only when there are none yet.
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

# Chocolate's fixes in the game's code (and stock CNF Larp's) are made for
# one build of the game executable, known by its hash; another build runs
# without them. (Reads the whole file once; not possible without the VC++
# runtime.)
if (-not $vc) {
    Write-Host 'Checking the game executable...'
    $build = @((Invoke-ChocolateExe (Join-Path $PSScriptRoot 'chocolate.exe') "inspect `"$exe`"").Out | Where-Object { $_ -match '^build\s' }) | Select-Object -First 1
    if (-not $build) {
        Write-Host "WARNING: $exe could not be read as a game executable (chocolate.exe inspect failed). Check the path."
    } elseif ($build -match 'unknown') {
        Write-Host 'WARNING: this game executable is not the build Chocolate is made for (Xbox Series master). The fixes'
        Write-Host '         it places in the game are skipped, and the game may stop or not start.'
    } else {
        Write-Host ("Game build: " + ($build -replace '^build\s+', ''))
    }
}

# What is optional and where it goes.
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'shader-replace'))) {
    Write-Host 'WARNING: bin\shader-replace is missing; the runner stops at start without it. Extract the whole zip again.'
}
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'SDL3.dll'))) {
    Write-Host 'Note: no bin\SDL3.dll: keyboard, mouse and Xbox (XInput) controllers work; SDL3.dll adds other pads. See SETUP.txt.'
}
$core = Join-Path $PSScriptRoot 'D3D12\D3D12Core.dll'
if (-not (Test-Path -LiteralPath $core)) {
    Write-Host "WARNING: no bin\D3D12\D3D12Core.dll (Microsoft's D3D12 Agility SDK 1.620). The game then runs on"
    Write-Host "         Windows' own Direct3D 12 runtime, which can stop the game with a device removal. Extract the"
    Write-Host '         whole zip again, or see SETUP.txt.'
} else {
    # Another version copied over this one: Windows can refuse Direct3D 12
    # altogether for it (0x887E0003; Darner 231e403 saw it with a 1.614).
    $cv = (Get-Item -LiteralPath $core).VersionInfo
    if ($cv.FileMajorPart -ne 1 -or $cv.FileMinorPart -ne 620) {
        Write-Host "WARNING: bin\D3D12\D3D12Core.dll is version $($cv.FileVersion), not the 1.620 this build was made for;"
        Write-Host '         Windows may refuse Direct3D 12 with it. Extract the whole zip again.'
    }
}

# NVIDIA's shader heap (driver setting 0x001ABC0F, 512 MiB by default):
# the pipelines the game loads after its loading screen can fill it, and the
# card is then lost (0x887A0005). LarpCity's crash guide names it the usual
# cause of that crash on NVIDIA. Set per program, so chocolate.exe needs its
# own; offered here, set only if you say yes (an administrator prompt).
if (-not $vc) {
    $runner = Join-Path $PSScriptRoot 'chocolate.exe'
    $heap = Get-ChocolateShaderHeap $runner
    if ($null -eq $heap) {
        # No NVIDIA driver to ask: nothing to do.
    } elseif ($heap -ge 1024) {
        Write-Host "NVIDIA shader heap for chocolate.exe: $heap MiB."
    } else {
        Write-Host "NVIDIA shader heap for chocolate.exe: $heap MiB (the driver's default). The game can lose the card"
        Write-Host '         (0x887A0005) once it loads its pipelines; 2048 MiB prevents that.'
        $answer = Read-Host 'Set it to 2048 MiB now? Windows asks for administrator rights. (Y/n)'
        if ($answer.Trim() -notmatch '^(?i)(n|no)$') {
            # Declining the administrator prompt throws; the check below says so.
            try { Start-Process -FilePath $runner -ArgumentList 'nv-profile', '--mb', '2048' -Verb RunAs -Wait -WindowStyle Hidden } catch { }
            $heap = Get-ChocolateShaderHeap $runner
            if ($heap -ge 1024) {
                Write-Host "NVIDIA shader heap for chocolate.exe: $heap MiB. (bin\chocolate.exe nv-profile --remove undoes it.)"
            } else {
                Write-Host 'Not set (administrator rights refused, or the driver said no). To do it later, in an administrator'
                Write-Host '         prompt: bin\chocolate.exe nv-profile --mb 2048'
            }
        } else {
            Write-Host 'Left as it is. To set it later, in an administrator prompt: bin\chocolate.exe nv-profile --mb 2048'
        }
    }
}
# The largest card's memory, from the display drivers' registry entries
# (Win32_VideoController's AdapterRAM stops at 4 GB). 0 when unreadable.
function Get-LargestCardMb {
    $best = 0
    try {
        $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
        foreach ($key in Get-ChildItem -LiteralPath $class -ErrorAction SilentlyContinue) {
            $v = (Get-ItemProperty -LiteralPath $key.PSPath -Name 'HardwareInformation.qwMemorySize' -ErrorAction SilentlyContinue).'HardwareInformation.qwMemorySize'
            if ($v) { $mb = [int64]$v / 1MB; if ($mb -gt $best) { $best = $mb } }
        }
    } catch { }
    return [int64]$best
}
Write-Host ''
$cardMb = Get-LargestCardMb
# The runner's own line: 8.5 GB or less runs as Series S (apps/chocolate/src/run.rs small_card).
if ($cardMb -gt 0 -and $cardMb -le 8704) {
    Write-Host ("Done. Your graphics card has {0:N1} GB: start the game with series-s.cmd." -f ($cardMb / 1024))
    Write-Host '      (series-x.cmd needs more card memory and runs at a few frames a second on it.)'
} elseif ($cardMb -gt 0) {
    Write-Host ("Done. Your graphics card has {0:N1} GB: start the game with series-x.cmd." -f ($cardMb / 1024))
} else {
    Write-Host 'Done. Start the game with series-s.cmd on a card with 8 GB or less, series-x.cmd on a bigger one.'
}
exit 0
