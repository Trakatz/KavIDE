# Builds Kav IDE and places KavIDE.exe next to the portable jdk\ folder.
# Requirements: rustup (stable-x86_64-pc-windows-gnu) and MinGW (scoop install mingw).
param([switch]$Debug)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\scoop\apps\mingw\current\bin;$env:Path"

if ($Debug) {
    cargo build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item target\debug\kav-ide.exe KavIDE.exe -Force
} else {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item target\release\kav-ide.exe KavIDE.exe -Force
}
Write-Host "Fertig: $PSScriptRoot\KavIDE.exe"
