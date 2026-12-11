# Tests packaging\windows\bin\options.ps1: reading and writing options.ini
# and carrying an earlier install over to a new one. Builds its installs in
# a temporary folder and removes it. Exit code 0 when every check passes.
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\package\test-options.ps1

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\..\packaging\windows\bin\options.ps1')

$failed = 0
function Check([bool]$Ok, [string]$What) {
    if ($Ok) { Write-Host "ok    $What" } else { Write-Host "FAIL  $What"; $script:failed++ }
}

# An install as the zip and configure leave it: bin\chocolate.exe, and
# options.ini once it was set up.
function New-Install([string]$Path, [string]$Options) {
    New-Item -ItemType Directory -Force -Path (Join-Path $Path 'bin') | Out-Null
    Set-Content -LiteralPath (Join-Path $Path 'bin\chocolate.exe') -Value 'not a real exe'
    # A [string] parameter turns $null into '': empty means not set up.
    if ($Options) { Set-Content -LiteralPath (Join-Path $Path 'options.ini') -Value $Options }
}

function Put([string]$Path, [string]$Text) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Path) | Out-Null
    Set-Content -LiteralPath $Path -Value $Text
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("chocolate-options-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    # options.ini: a key's line is changed in place and comments are kept.
    $ini = Join-Path $tmp 'o.ini'
    Set-Content -LiteralPath $ini -Value "; comment`r`nframe_rate=30`r`ngame_exe="
    Set-ChocolateOption $ini 'game_exe' 'D:\game\game.exe'
    $o = Read-ChocolateOptions $ini
    Check ($o['game_exe'] -eq 'D:\game\game.exe' -and $o['frame_rate'] -eq '30') 'Set-ChocolateOption changes one key'
    Check ((Get-Content -LiteralPath $ini)[0] -eq '; comment') 'Set-ChocolateOption keeps comments'

    # Two earlier installs and the new one, side by side as "Extract All"
    # leaves them.
    $root = Join-Path $tmp 'games'
    $older = Join-Path $root 'chocolate-v0.1.0-alpha.10-windows-x64-FULL'
    $prev = Join-Path $root 'chocolate-v0.1.0-alpha.11-windows-x64-FULL'
    $new = Join-Path $root 'chocolate-v0.1.0-alpha.12-windows-x64-FULL'
    $notSetUp = Join-Path $root 'chocolate-unconfigured'
    New-Install $older "game_exe=D:\old.exe"
    (Get-Item -LiteralPath (Join-Path $older 'options.ini')).LastWriteTimeUtc = [datetime]::UtcNow.AddDays(-3)
    New-Install $prev "game_exe=D:\game\game.exe`r`nframe_rate=60`r`ncache_dir=`r`ndata_dir="
    New-Install $notSetUp $null
    New-Install $new $null
    New-Item -ItemType Directory -Path (Join-Path $root 'unrelated') | Out-Null
    Put (Join-Path $prev 'data\7952987A\saves\slot0.sav') 'save'
    Put (Join-Path $prev 'mods\a.txt') 'mod'
    Put (Join-Path $prev 'cache\shaders\entry.bin') 'shader'
    Put (Join-Path $prev 'cache\pipelines\blob.bin') 'blob'

    Check ((Find-ChocolatePreviousInstall $new) -eq $prev) 'the install whose options.ini changed last is found'
    Check ($null -eq (Find-ChocolatePreviousInstall (Join-Path $tmp 'nowhere\x'))) 'no earlier install in an empty folder'
    $alone = Join-Path $tmp 'alone\chocolate'
    New-Install $alone $null
    Check ($null -eq (Find-ChocolatePreviousInstall $alone)) 'an install does not find itself'

    # configure has made the new install's empty folders already.
    foreach ($d in 'data', 'mods', 'cache') { New-Item -ItemType Directory -Path (Join-Path $new $d) | Out-Null }
    $steps = Get-ChocolateCarryOver $prev $new
    $plan = ($steps | ForEach-Object { "$($_.Kind):$($_.Action)" }) -join ','
    Check ($plan -eq 'options:copy,data:copy,mods:copy,cache:move') "the plan copies options, data, mods and moves the cache ($plan)"

    Invoke-ChocolateCarryOver $steps
    Check ((Read-ChocolateOptions (Join-Path $new 'options.ini'))['game_exe'] -eq 'D:\game\game.exe') 'options.ini was copied'
    Check ((Get-Content -LiteralPath (Join-Path $new 'data\7952987A\saves\slot0.sav')) -eq 'save') 'the save was copied'
    Check (Test-Path -LiteralPath (Join-Path $prev 'data\7952987A\saves\slot0.sav')) 'the earlier install keeps its save'
    Check (Test-Path -LiteralPath (Join-Path $new 'mods\a.txt')) 'mods were copied'
    Check (Test-Path -LiteralPath (Join-Path $new 'cache\pipelines\blob.bin')) 'the cache was moved in'
    Check (-not (Test-Path -LiteralPath (Join-Path $prev 'cache'))) 'the cache left the earlier install'
    Check ((Get-ChocolateCarryOver $prev $new).Count -eq 0) 'nothing more to carry over once done'

    # Folders the earlier install kept elsewhere stay where options.ini says.
    $a = Join-Path $tmp 'b\a'; $b = Join-Path $tmp 'b\b'
    New-Install $a "cache_dir=E:\cache`r`ndata_dir=E:\data"
    New-Install $b $null
    Put (Join-Path $a 'cache\x.bin') 'x'
    Put (Join-Path $a 'data\x.sav') 'x'
    $plan = ((Get-ChocolateCarryOver $a $b) | ForEach-Object { $_.Kind }) -join ','
    Check ($plan -eq 'options') "folders kept elsewhere are not carried ($plan)"

    # Nothing of the new install's own is ever replaced.
    $c = Join-Path $tmp 'c\a'; $d = Join-Path $tmp 'c\b'
    New-Install $c "game_exe=x"
    New-Install $d "game_exe=mine"
    Put (Join-Path $c 'data\s.sav') 'theirs'
    Put (Join-Path $d 'data\s.sav') 'mine'
    Put (Join-Path $c 'cache\x.bin') 'theirs'
    Put (Join-Path $d 'cache\y.bin') 'mine'
    Check ((Get-ChocolateCarryOver $c $d).Count -eq 0) 'a set-up install with data and cache takes nothing'
    $copy = @(@{ Kind = 'data'; Action = 'copy'; Source = (Join-Path $c 'data'); Target = (Join-Path $d 'data') })
    Invoke-ChocolateCarryOver $copy
    Check ((Get-Content -LiteralPath (Join-Path $d 'data\s.sav')) -eq 'mine') 'a copy never overwrites a file'
    $move = @(@{ Kind = 'cache'; Action = 'move'; Source = (Join-Path $c 'cache'); Target = (Join-Path $d 'cache') })
    $threw = $false
    try { Invoke-ChocolateCarryOver $move } catch { $threw = $true }
    Check ($threw -and (Test-Path -LiteralPath (Join-Path $c 'cache\x.bin')) -and (Test-Path -LiteralPath (Join-Path $d 'cache\y.bin'))) 'a move onto a filled cache is refused and touches neither'
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force
}

if ($failed) { Write-Host "$failed check(s) failed"; exit 1 }
Write-Host 'all checks passed'
exit 0
