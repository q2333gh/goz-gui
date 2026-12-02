# Install latest goz-gui.exe from this branch's CI artifact (or a local path).
# Usage (PowerShell as your user):
#   irm https://raw.githubusercontent.com/q2333gh/goz-gui/cursor/argus-rewrite-e967/scripts/install-windows.ps1 | iex
#   # or from a clone:
#   ./scripts/install-windows.ps1
#   ./scripts/install-windows.ps1 -LocalExe C:\path\to\goz-gui.exe

param(
    [string] $Branch = "cursor/argus-rewrite-e967",
    [string] $InstallDir = "$env:LOCALAPPDATA\goz-gui",
    [string] $LocalExe = ""
)

$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force $InstallDir | Out-Null
$dest = Join-Path $InstallDir "goz-gui.exe"

if ($LocalExe -and (Test-Path $LocalExe)) {
    Copy-Item -Force $LocalExe $dest
    Write-Host "Installed local exe -> $dest"
} else {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
        throw "Need GitHub CLI (gh) authenticated, or pass -LocalExe path\to\goz-gui.exe"
    }
    $runId = gh run list --repo q2333gh/goz-gui --branch $Branch --workflow ci.yml --status success --limit 20 --json databaseId,name,conclusion,event |
        ConvertFrom-Json |
        Where-Object { $_.event -eq "workflow_dispatch" -or $_.name -match "ci" } |
        Select-Object -First 1 -ExpandProperty databaseId
    if (-not $runId) { throw "No successful ci run on $Branch" }

    $tmp = Join-Path $env:TEMP "goz-gui-art"
    if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
    New-Item -ItemType Directory -Force $tmp | Out-Null
    gh run download $runId --repo q2333gh/goz-gui -n goz-gui-windows-x86_64 -D $tmp
    $exe = Get-ChildItem -Path $tmp -Filter goz-gui.exe -Recurse | Select-Object -First 1
    if (-not $exe) { throw "Artifact missing goz-gui.exe (dispatch ci with release_exe=true first)" }
    Copy-Item -Force $exe.FullName $dest
    Write-Host "Downloaded run $runId -> $dest"
}

# Start menu shortcut
$w = New-Object -ComObject WScript.Shell
$lnkPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\goz-gui.lnk"
$lnk = $w.CreateShortcut($lnkPath)
$lnk.TargetPath = $dest
$lnk.WorkingDirectory = $InstallDir
$lnk.Description = "goz-gui Argus UI"
$lnk.Save()

Write-Host "Shortcut: $lnkPath"
Write-Host "Launch:   Start-Process `"$dest`" --stub"
Write-Host "With gozd: Start-Process `"$dest`" --data-source auto"
