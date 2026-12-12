<#
.SYNOPSIS
Chocolate's runtimes: shows which are installed, and downloads, verifies and
installs them from their publishers.

.DESCRIPTION
Reads runtimes.json beside this script: the exact download address and
SHA-256 of every file. Files go beside chocolate.exe (this script's folder
unless -Destination names another), where chocolate.exe looks for them:
D3D12\, dlss\, streamline\, fsr\, mfg\ and SDL3.dll. Nothing outside that
folder is touched, so other runners keep their own files.

A download is staged in a folder of its own, every file's SHA-256 is checked
there, and only then are the files put in place. If anything fails, the
files that were there before are put back.

.PARAMETER Action
Status (default): list every runtime and its state.
Install: install the named -Components that are missing.
Repair: install the named -Components again where a file is missing or wrong.
All: install every runtime this PC's card and Chocolate can use, without the
optional ones unless -Optional names them.

.PARAMETER Components
D3D12, SDL3, DLSS, DLSSRR, DLSSINT8, Streamline, MFG, FSR, XeSS.

.PARAMETER Optional
With -Action All: optional components to add (MFG).

.PARAMETER Destination
The folder that holds chocolate.exe. Default: this script's folder. For a
build of your own started from AmericasLauncher, name the folder of that
chocolate.exe (for example C:\src\chocolate\target\release).

.PARAMETER Gpu
nvidia, amd or intel: overrides the card found (for checking what another
PC would get).

.PARAMETER AllowUnsupported
Install a runtime Chocolate has no backend for anyway (it will not be used).

.PARAMETER Json
Status as JSON on standard output.

.EXAMPLE
.\runtimes.cmd
.EXAMPLE
.\runtimes.cmd -Action All
.EXAMPLE
.\runtimes.cmd -Action All -Optional MFG
.EXAMPLE
.\runtimes.cmd -Action Repair -Components DLSS,Streamline
.EXAMPLE
powershell -ExecutionPolicy Bypass -File bin\runtimes.ps1 -Action All -Destination "C:\My Games\chocolate\target\release"
#>
[CmdletBinding()]
param(
    [ValidateSet('Status', 'Install', 'Repair', 'All')]
    [string]$Action = 'Status',
    [string[]]$Components = @(),
    [string[]]$Optional = @(),
    [string]$Destination = '',
    [string]$Manifest = '',
    [ValidateSet('', 'nvidia', 'amd', 'intel')]
    [string]$Gpu = '',
    [switch]$AllowUnsupported,
    [switch]$Json
)

$ErrorActionPreference = 'Stop'
# Windows PowerShell 5.1 leaves $PSScriptRoot empty in an advanced script's
# parameter defaults, so the folder defaults are given here.
if (-not $Destination) { $Destination = $PSScriptRoot }
if (-not $Manifest) { $Manifest = Join-Path $PSScriptRoot 'runtimes.json' }
$ProgressPreference = 'SilentlyContinue'
# Windows PowerShell 5.1 has no $IsWindows: it only runs on Windows.
$onWindows = if ($null -eq (Get-Variable IsWindows -ErrorAction SilentlyContinue)) { $true } else { $IsWindows }

function Fail([string]$Message) {
    Write-Host "ERROR: $Message" -ForegroundColor Red
    exit 1
}

if (-not (Test-Path -LiteralPath $Manifest -PathType Leaf)) { Fail "no runtime manifest at $Manifest" }
$doc = Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json
if ($doc.schema -ne 1) { Fail "runtime manifest schema $($doc.schema) is not one this script reads (1)" }
$all = @($doc.components)
$Destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
# A comma-separated list arrives as one string through powershell -File.
$Components = @($Components | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$Optional = @($Optional | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($name in @($Components) + @($Optional)) {
    if (-not ($all | Where-Object { $_.id -ieq $name })) {
        Fail "no runtime named '$name' (there are: $(($all | ForEach-Object { $_.id }) -join ', '))"
    }
}

# The cards of this PC, by vendor: a runtime for another vendor's cards is
# skipped. A PC with two (a laptop) has both.
function Get-GpuVendors {
    if ($Gpu) { return @($Gpu) }
    if (-not $onWindows) { return @() }
    $names = @()
    try { $names = @(Get-CimInstance Win32_VideoController -ErrorAction Stop | ForEach-Object { $_.Name }) } catch { }
    $found = @()
    foreach ($n in $names) {
        if ($n -match 'NVIDIA|GeForce|RTX|Quadro') { $found += 'nvidia' }
        elseif ($n -match 'AMD|Radeon') { $found += 'amd' }
        elseif ($n -match 'Intel|Arc') { $found += 'intel' }
    }
    return @($found | Select-Object -Unique)
}
$vendors = @(Get-GpuVendors)
$script:CardNames = @()
if ($onWindows -and -not $Gpu) {
    try { $script:CardNames = @(Get-CimInstance Win32_VideoController -ErrorAction Stop | ForEach-Object { "$($_.Name) (driver $($_.DriverVersion))" }) } catch { }
}

function Get-FolderOf($c) {
    if ($c.folder) { Join-Path $Destination $c.folder } else { $Destination }
}

function Get-Sha256([string]$Path) {
    (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
}

# What is wrong with a file, or nothing: missing, another SHA-256, or (on
# Windows, for a publisher's DLL) no valid signature of that publisher.
function Get-FileProblem([string]$Path, [string]$Sha256, [string]$Signer) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return 'missing' }
    $actual = Get-Sha256 $Path
    if ($actual -ne $Sha256.ToLowerInvariant()) { return "SHA-256 is $actual, expected $($Sha256.ToLowerInvariant())" }
    if ($Signer -and $onWindows -and [IO.Path]::GetExtension($Path) -eq '.dll') {
        $signature = Get-AuthenticodeSignature -LiteralPath $Path
        if ($signature.Status -ne 'Valid' -or
            $signature.SignerCertificate.Subject -notmatch ('^CN=' + [regex]::Escape($Signer) + '(,|$)')) {
            return "no valid signature of $Signer (status: $($signature.Status))"
        }
    }
    return $null
}

# Why Chocolate or this PC cannot use a runtime, or nothing.
function Get-Unsupported($c) {
    if (-not $c.supported) { return $c.unsupportedReason }
    if ($c.gpu -ne 'any' -and $vendors.Count -gt 0 -and $vendors -notcontains $c.gpu) {
        return "for $($c.gpu.ToUpperInvariant()) cards; this PC has $(($vendors | ForEach-Object { $_.ToUpperInvariant() }) -join ', ')"
    }
    return $null
}

# Installed (every file that is loaded is the pinned one), Missing (none of
# them is there), Version mismatch (some are there and are not the pinned
# ones: another version, or damaged), Unsupported.
function Get-State($c) {
    $folder = Get-FolderOf $c
    $needed = @($c.files | Where-Object { -not $_.license })
    $problems = @()
    $present = 0
    foreach ($f in $needed) {
        $path = Join-Path $folder $f.name
        if (Test-Path -LiteralPath $path -PathType Leaf) { $present++ }
        $p = Get-FileProblem $path $f.sha256 $c.signer
        if ($p) { $problems += "$($f.name): $p" }
    }
    $unsupported = Get-Unsupported $c
    $state = if ($problems.Count -eq 0) { 'Installed' } elseif ($present -eq 0) { 'Missing' } else { 'Version mismatch' }
    if ($unsupported -and $state -ne 'Installed') { $state = 'Unsupported' }
    [pscustomobject]@{
        Id = $c.id; Label = $c.label; State = $state; Optional = [bool]$c.optional
        Folder = $folder; Problems = $problems; Unsupported = $unsupported
        Note = if ($c.note) { $c.note } else { $c.unsupportedReason }
    }
}

function Save-Upstream([string]$Uri, [string]$Path) {
    if ($Uri -notmatch '^https://') { throw "refusing a download address that is not https: $Uri" }
    $curl = Get-Command curl.exe, curl -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($curl) {
        & $curl.Source --location --fail --silent --show-error --retry 2 --proto '=https' --proto-redir '=https' --output $Path $Uri
        if ($LASTEXITCODE -ne 0) { throw "download failed (curl exit $LASTEXITCODE): $Uri. Check the internet connection, a firewall or proxy, and free disk space, then run Repair." }
    } else {
        try { Invoke-WebRequest -Uri $Uri -OutFile $Path -UseBasicParsing }
        catch { throw "download failed: $Uri ($($_.Exception.Message)). Check the internet connection, a firewall or proxy, then run Repair." }
    }
}

# Downloads a component into a staging folder beside its place (the same
# drive, so putting files in place is a rename), verifies every file there,
# then swaps them in. The files that were there are kept in the staging
# folder until every new one is in place, and put back if one is not.
function Install-Component($c) {
    $folder = Get-FolderOf $c
    $stageRoot = Join-Path $Destination '.runtime-staging'
    $stage = Join-Path $stageRoot ("$($c.id)-" + [guid]::NewGuid().ToString('N'))
    $new = Join-Path $stage 'new'
    $old = Join-Path $stage 'previous'
    $zip = $null
    $moved = @()
    $placed = @()
    try {
        [IO.Directory]::CreateDirectory($new) | Out-Null
        [IO.Directory]::CreateDirectory($old) | Out-Null
        Write-Host "  downloading $($c.label) ..."
        if ($c.archive) {
            $archive = Join-Path $stage 'archive.part'
            Save-Upstream $c.archive $archive
            $p = Get-FileProblem $archive $c.archiveSha256 ''
            if ($p) { throw "the downloaded archive failed its check ($p). Nothing was changed. The download may be cut short or the publisher may have replaced the file: run Repair again, and report it if it repeats." }
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        }
        $n = 0
        foreach ($f in $c.files) {
            $n++
            $staged = Join-Path $new $f.name
            [IO.Directory]::CreateDirectory((Split-Path -Parent $staged)) | Out-Null
            if ($zip) {
                $entry = $zip.GetEntry($f.source)
                if (-not $entry) { throw "the archive has no '$($f.source)'" }
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $staged)
            } else {
                Write-Host "    file $n of $($c.files.Count): $($f.name)"
                Save-Upstream "$($c.base)/$($f.source)" $staged
            }
            $p = Get-FileProblem $staged $f.sha256 $c.signer
            if ($p) { throw "$($f.name) failed its check ($p). Nothing was changed." }
        }
        if ($zip) { $zip.Dispose(); $zip = $null }
        Write-Host "  verified $($c.files.Count) file(s); installing into $folder"
        foreach ($f in $c.files) {
            $target = Join-Path $folder $f.name
            [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
            if (Test-Path -LiteralPath $target -PathType Leaf) {
                $keep = Join-Path $old $f.name
                [IO.Directory]::CreateDirectory((Split-Path -Parent $keep)) | Out-Null
                try { [IO.File]::Move($target, $keep) }
                catch { throw "$target is in use or cannot be written ($($_.Exception.Message)). Close the game and any launcher, then run Repair." }
                $moved += , @($keep, $target)
            }
            [IO.File]::Move((Join-Path $new $f.name), $target)
            $placed += $target
        }
        return $true
    } catch {
        # Back to what was there: the new files out, the old ones in.
        foreach ($t in $placed) { try { [IO.File]::Delete($t) } catch { } }
        foreach ($pair in $moved) { try { [IO.File]::Move($pair[0], $pair[1]) } catch { Write-Host "  could not put back $($pair[1]): it is kept at $($pair[0])" -ForegroundColor Yellow; $script:KeepStage = $true } }
        Write-Host "  FAILED: $($c.label): $($_.Exception.Message)" -ForegroundColor Red
        if ($moved.Count -gt 0) { Write-Host '  the files that were there before are back in place.' }
        return $false
    } finally {
        if ($zip) { $zip.Dispose() }
        if (-not $script:KeepStage -and (Test-Path -LiteralPath $stage)) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
        if ((Test-Path -LiteralPath $stageRoot) -and -not (Get-ChildItem -LiteralPath $stageRoot -Force)) { Remove-Item -LiteralPath $stageRoot -Force -ErrorAction SilentlyContinue }
    }
}

function Show-Status($states) {
    Write-Host ''
    Write-Host "Chocolate runtimes in $Destination"
    if ($script:CardNames.Count) { Write-Host "Cards: $($script:CardNames -join '; ')" }
    elseif ($Gpu) { Write-Host "Cards: taken as $Gpu (-Gpu)" }
    Write-Host ''
    foreach ($s in $states) {
        $colour = switch ($s.State) { 'Installed' { 'Green' } 'Missing' { 'Yellow' } 'Version mismatch' { 'Red' } default { 'DarkGray' } }
        $tag = if ($s.Optional) { ' (optional)' } else { '' }
        Write-Host ("  {0,-17}" -f $s.State) -ForegroundColor $colour -NoNewline
        Write-Host ("{0,-11}{1}{2}" -f $s.Id, $s.Label, $tag)
        if ($s.State -eq 'Unsupported') { Write-Host "                   $($s.Unsupported)" -ForegroundColor DarkGray }
        elseif ($s.State -eq 'Version mismatch') { foreach ($p in $s.Problems) { Write-Host "                   $p" -ForegroundColor DarkGray } }
    }
    Write-Host ''
    Write-Host 'Installed means the files are in place and are the pinned ones. Whether a'
    Write-Host 'feature is in use is the game''s to say: the log''s lines for DLSS, FSR,'
    Write-Host 'Streamline and frame generation, and "chocolate.exe runtimes".'
    Write-Host ''
    Write-Host 'Install what this PC can use:   runtimes.cmd -Action All'
    Write-Host 'Fix a runtime:                  runtimes.cmd -Action Repair -Components <name>'
}

$states = @($all | ForEach-Object { Get-State $_ })
if ($Action -eq 'Status') {
    if ($Json) { $states | ConvertTo-Json -Depth 4 } else { Show-Status $states }
    exit 0
}

# What to install.
$todo = @()
if ($Action -eq 'All') {
    foreach ($c in $all) {
        $s = $states | Where-Object { $_.Id -eq $c.id }
        if ($s.State -eq 'Installed') { continue }
        if ($c.optional -and -not ($Optional | Where-Object { $_ -ieq $c.id })) { continue }
        if ($s.Unsupported -and -not $AllowUnsupported) {
            Write-Host "skipped  $($c.id): $($s.Unsupported)" -ForegroundColor DarkGray
            continue
        }
        $todo += $c
    }
} else {
    if ($Components.Count -eq 0) { Fail "-Action $Action needs -Components (one or more of: $(($all | ForEach-Object { $_.id }) -join ', '))" }
    foreach ($name in $Components) {
        $c = $all | Where-Object { $_.id -ieq $name }
        $s = $states | Where-Object { $_.Id -eq $c.id }
        if ($s.State -eq 'Installed') { Write-Host "ok       $($c.id): already installed and verified"; continue }
        if ($s.Unsupported -and -not $AllowUnsupported) {
            Write-Host "skipped  $($c.id): $($s.Unsupported) (-AllowUnsupported installs it anyway)" -ForegroundColor DarkGray
            continue
        }
        if ($Action -eq 'Install' -and $s.State -eq 'Version mismatch') {
            Write-Host "skipped  $($c.id): other files are there ($($s.Problems -join '; ')). Use -Action Repair to replace them." -ForegroundColor Yellow
            continue
        }
        $todo += $c
    }
}

$failed = @()
$done = @()
$previousTls = [Net.ServicePointManager]::SecurityProtocol
try {
    [Net.ServicePointManager]::SecurityProtocol = $previousTls -bor [Net.SecurityProtocolType]::Tls12
    $i = 0
    foreach ($c in $todo) {
        $i++
        Write-Host "[$i/$($todo.Count)] $($c.label)"
        if (Install-Component $c) {
            $after = Get-State $c
            if ($after.State -eq 'Installed') { $done += $c.id; Write-Host '  installed and verified.' -ForegroundColor Green }
            else { $failed += $c.id; Write-Host "  in place but not verified: $($after.Problems -join '; ')" -ForegroundColor Red }
        } else { $failed += $c.id }
    }
} finally {
    [Net.ServicePointManager]::SecurityProtocol = $previousTls
}

Show-Status @($all | ForEach-Object { Get-State $_ })
if ($done.Count) { Write-Host "Installed now: $($done -join ', ')" -ForegroundColor Green }
if ($failed.Count) { Write-Host "Failed: $($failed -join ', ') (nothing of theirs was changed; see the messages above)" -ForegroundColor Red; exit 1 }
exit 0
