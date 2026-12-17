# Copies the portable KavIDE (exe, JDK, toolchains, settings, projects) to a folder or USB stick.
# Usage:  powershell -ExecutionPolicy Bypass -File make-usb.ps1 E:\KavIDE
param([Parameter(Mandatory = $true)][string]$Target)

$src = $PSScriptRoot
New-Item -ItemType Directory -Force $Target | Out-Null

foreach ($f in 'KavIDE.exe', 'KavIDE-TUI.exe', 'README.md') {
    Copy-Item (Join-Path $src $f) $Target -Force
}
foreach ($d in 'jdk', 'tools', 'data', 'themes', 'Projects') {
    $from = Join-Path $src $d
    if (Test-Path $from) {
        Write-Host "copy $d ..."
        # /MIR keeps the target in sync, /MT copies with 16 threads, quiet output
        # state.json (open folder, recent files) belongs to this PC, the stick starts fresh
        robocopy $from (Join-Path $Target $d) /MIR /MT:16 /NFL /NDL /NJH /NJS /NP /XF state.json | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "robocopy failed for $d ($LASTEXITCODE)" }
    }
}
Write-Host "Done: $Target  - start KavIDE.exe (window) or KavIDE-TUI.exe (terminal mode) there."
