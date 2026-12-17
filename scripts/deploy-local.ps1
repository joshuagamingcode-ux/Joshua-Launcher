<#
.SYNOPSIS
Deploys the locally built JoshuaLauncher.exe into the installed copy.

.DESCRIPTION
While we are still testing the same 1.0.0 version there is no release to
update from, so this script copies the fresh build over the installed copy
(found through the "Joshua Launcher" shortcut unless -InstallDir is given).
It refuses to run while Joshua Launcher or the game is open (use -Stop to
close them first). The guide is copied too unless -NoGuide is passed.

On the next start the exe refreshes D3D12\, fsr\, dlss\, shader-replace\ and mods\
beside itself automatically (the .joshua-bundle stamp changes). Saves,
settings and cache in %LOCALAPPDATA%\JoshuaLauncher are not touched.

.PARAMETER Build
Run `cargo build --release -p joshua-launcher` first, with JOSHUA_BUNDLE_DIR pointing
at the bundle folder beside the repository and without JOSHUA_VERSION (so
the build reports the working version, 1.0.0).

.PARAMETER Stop
Stop any running JoshuaLauncher.exe (launcher and/or game) before copying.

.EXAMPLE
.\scripts\deploy-local.ps1 -Build
.EXAMPLE
.\scripts\deploy-local.ps1 -InstallDir 'D:\Joshua Launcher'
#>
[CmdletBinding()]
param(
    [string]$InstallDir,
    [string]$SourceExe,
    [switch]$Build,
    [switch]$Stop,
    [switch]$NoGuide
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$bundleDir = Join-Path (Split-Path -Parent $repoRoot) 'bundle'

if (-not $SourceExe) {
    $SourceExe = Join-Path $repoRoot 'target\release\JoshuaLauncher.exe'
}

if ($Build) {
    if (Test-Path -LiteralPath $bundleDir) {
        $env:JOSHUA_BUNDLE_DIR = $bundleDir
    }
    Remove-Item Env:JOSHUA_VERSION -ErrorAction SilentlyContinue
    Write-Host "Building release..."
    Push-Location -LiteralPath $repoRoot
    try {
        & cargo build --release -p joshua-launcher
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $SourceExe)) {
    throw "No build found at '$SourceExe'. Build it first or pass -Build."
}
$source = (Resolve-Path -LiteralPath $SourceExe).Path

function Find-InstalledDir {
    $links = @(
        (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Joshua Launcher.lnk'),
        (Join-Path ([Environment]::GetFolderPath('Programs')) 'Joshua Launcher.lnk'),
        (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Joshua Launcher.lnk'),
        (Join-Path $env:PUBLIC 'Desktop\Joshua Launcher.lnk')
    )
    try { $shell = New-Object -ComObject WScript.Shell } catch { $shell = $null }
    if ($shell) {
        foreach ($lnk in ($links | Where-Object { $_ } | Select-Object -Unique)) {
            if (-not (Test-Path -LiteralPath $lnk)) { continue }
            try {
                $target = $shell.CreateShortcut($lnk).TargetPath
                if (-not $target) { continue }
                if ((Split-Path -Leaf $target) -ine 'JoshuaLauncher.exe') { continue }
                $dir = Split-Path -Parent $target
                if ($dir -ieq $repoRoot) { continue }
                if (Test-Path -LiteralPath (Join-Path $dir 'JoshuaLauncher.exe')) { return $dir }
            } catch { }
        }
    }
    $guesses = @(
        (Join-Path $env:SystemDrive 'Games\Joshua Launcher'),
        (Join-Path (Split-Path -Parent $repoRoot) 'Joshua Launcher')
    )
    foreach ($guess in $guesses) {
        if (Test-Path -LiteralPath (Join-Path $guess 'JoshuaLauncher.exe')) { return $guess }
    }
    return $null
}

if (-not $InstallDir) {
    $InstallDir = Find-InstalledDir
    if (-not $InstallDir) {
        throw 'Could not find the installed Joshua Launcher. Pass -InstallDir "D:\Joshua Launcher".'
    }
}
if (-not (Test-Path -LiteralPath $InstallDir)) {
    throw "Install folder does not exist: '$InstallDir'."
}
$install = (Resolve-Path -LiteralPath $InstallDir).Path
$target = Join-Path $install 'JoshuaLauncher.exe'
if (-not (Test-Path -LiteralPath $target)) {
    throw "No JoshuaLauncher.exe in '$install'. Use the setup wizard to install it there first."
}
if ($source -ieq $target) {
    throw 'The source build and the installed copy are the same file.'
}

$running = @(Get-Process -Name 'JoshuaLauncher' -ErrorAction SilentlyContinue)
if ($running.Count -gt 0) {
    if ($Stop) {
        Write-Host "Stopping running Joshua Launcher / game (PID $($running.Id -join ', '))..."
        $running | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 800
    } else {
        throw "Joshua Launcher or the game is running (PID: $($running.Id -join ', ')). Close it first or pass -Stop."
    }
}

Write-Host "Deploying $source"
Write-Host "       to $target"
$temp = Join-Path $install 'JoshuaLauncher.exe.new'
Copy-Item -LiteralPath $source -Destination $temp -Force
$wantHash = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
$gotHash = (Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash
if ($wantHash -ne $gotHash) {
    Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
    throw 'Copy verification failed (hash mismatch); the installed copy was not changed.'
}
Move-Item -LiteralPath $temp -Destination $target -Force
$finalHash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
if ($finalHash -ne $wantHash) {
    throw 'Installed file hash does not match the build.'
}

if (-not $NoGuide) {
    $guideSrc = Join-Path $repoRoot 'apps/joshua-launcher\assets\guide.html'
    if (Test-Path -LiteralPath $guideSrc) {
        Copy-Item -LiteralPath $guideSrc -Destination (Join-Path $install 'Joshua Launcher Guide.html') -Force
        Write-Host 'Guide copied.'
    }
}

$vi = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($target)
Write-Host ''
Write-Host "Deployed to: $target"
Write-Host "Version    : $($vi.FileVersion)"
Write-Host "Size       : $((Get-Item -LiteralPath $target).Length) bytes"
Write-Host "SHA-256    : $wantHash"
Write-Host ''
Write-Host 'Start it from the shortcut: D3D12, fsr, dlss, shader-replace and mods refresh themselves on start.'
