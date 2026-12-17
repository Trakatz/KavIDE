<#
  KavIDE tool installer - no admin rights needed.
  Downloads the official portable packages into the KavIDE folder:
    <Root>\jdk            Java (Eclipse Temurin, newest LTS)
    <Root>\tools\<name>   everything else
  Nothing is installed into Windows, PATH and registry stay untouched.

  usage:  powershell -ExecutionPolicy Bypass -File get-tools.ps1 [-Root <KavIDE folder>] [-Force] [name ...]
          powershell -ExecutionPolicy Bypass -File get-tools.ps1 -Check   (installed vs. newest version)
  names:  jdk mingw python node go kotlin ruby php dart lua busybox dotnet rust
          no names = all that are missing. -Force reinstalls them (= update).
#>
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [switch]$Force,
    [switch]$Check,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Names
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.IO.Compression.FileSystem

$Tools = Join-Path $Root 'tools'
$Dl = Join-Path $Tools '.downloads'
New-Item -ItemType Directory -Force $Dl | Out-Null
$UA = @{ 'User-Agent' = 'KavIDE-tool-installer' }

function Get-Json($url) { Invoke-RestMethod -Uri $url -Headers $UA -UseBasicParsing }
function Get-Text($url) { (Invoke-WebRequest -Uri $url -Headers $UA -UseBasicParsing).Content }

$script:Fetched = @()
function Get-File($url, $name) {
    $dst = Join-Path $Dl $name
    $script:Fetched += $dst
    # a download left from a broken run is reused; -Force (update) always gets a fresh one
    if (-not $Force -and (Test-Path $dst) -and (Get-Item $dst).Length -gt 0) { return $dst }
    Write-Host "  downloading $url"
    $part = "$dst.part"
    $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
    if (Test-Path $curl) {
        & $curl -L --fail --retry 3 -s -o $part $url
        if ($LASTEXITCODE -ne 0) { throw "download failed ($LASTEXITCODE): $url" }
    } else {
        Invoke-WebRequest -Uri $url -Headers $UA -UseBasicParsing -OutFile $part
    }
    Move-Item -Force $part $dst
    return $dst
}

# Extract an archive into $dest. If it has one top folder, its contents become $dest.
function Expand-Into($archive, $dest, [bool]$stripSingle = $true) {
    $tmp = "$dest.tmp"
    if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
    New-Item -ItemType Directory $tmp | Out-Null
    if ($archive -match '\.(zip|nupkg)$') {
        [IO.Compression.ZipFile]::ExtractToDirectory($archive, $tmp)
    } else {
        # Windows 10/11 ship tar.exe (libarchive), it also reads .7z
        & (Join-Path $env:SystemRoot 'System32\tar.exe') -xf $archive -C $tmp
        if ($LASTEXITCODE -ne 0) { throw "could not extract $archive" }
    }
    $src = $tmp
    $items = @(Get-ChildItem -Force $tmp)
    if ($stripSingle -and $items.Count -eq 1 -and $items[0].PSIsContainer) { $src = $items[0].FullName }
    if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
    Move-Item $src $dest
    if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
}

function Get-GhAsset($repo, $pattern, [bool]$latest = $true) {
    $rels = if ($latest) { @(Get-Json "https://api.github.com/repos/$repo/releases/latest") } else { @(Get-Json "https://api.github.com/repos/$repo/releases?per_page=15") }
    foreach ($r in $rels) {
        if ($r.prerelease) { continue }
        foreach ($a in $r.assets) { if ($a.name -match $pattern) { return $a } }
    }
    throw "no asset $pattern in $repo"
}

# Run an installer quietly. Windows PowerShell 5.1 would turn its stderr chatter
# into a terminating error under 'Stop', so relax that just for this call.
function Invoke-Quiet($exe, [string[]]$argv) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & $exe @argv 2>&1 | Out-Null; $code = $LASTEXITCODE } finally { $ErrorActionPreference = $old }
    return $code
}

# stdout+stderr of a program as one string, without PS 5.1 turning stderr into errors
function Get-Out($exe, [string[]]$argv) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { return ((& $exe @argv 2>&1) | Out-String).Trim() } catch { return '' } finally { $ErrorActionPreference = $old }
}

function VerKey($v) { ($v -split '\.' | ForEach-Object { '{0:D6}' -f [int]$_ }) -join '.' }

# ---------------------------------------------------------------- tools
# each returns a version text; 'Test' says whether it is already there

$Defs = [ordered]@{}

$Defs.jdk = @{ Test = { Test-Path (Join-Path $Root 'jdk\bin\javac.exe') }; Run = {
    $lts = (Get-Json 'https://api.adoptium.net/v3/info/available_releases').most_recent_lts
    $a = @(Get-Json "https://api.adoptium.net/v3/assets/latest/$lts/hotspot?architecture=x64&image_type=jdk&os=windows&vendor=eclipse")[0]
    $p = $a.binary.package
    Expand-Into (Get-File $p.link $p.name) (Join-Path $Root 'jdk')
    "Temurin $($a.release_name)"
} }

$Defs.mingw = @{ Test = { Test-Path "$Tools\mingw\bin\gcc.exe" }; Run = {
    $a = Get-GhAsset 'brechtsanders/winlibs_mingw' '^winlibs-x86_64-posix-seh-gcc-[\d.]+-mingw-w64msvcrt-[\d.]+-r\d+\.zip$' $false
    Expand-Into (Get-File $a.browser_download_url $a.name) "$Tools\mingw"
    $a.name
} }

$Defs.python = @{ Test = { Test-Path "$Tools\python\python.exe" }; Run = {
    $vs = (Get-Json 'https://api.nuget.org/v3-flatcontainer/python/index.json').versions | Where-Object { $_ -match '^\d+\.\d+\.\d+$' }
    $v = $vs | Sort-Object { VerKey $_ } | Select-Object -Last 1
    $f = Get-File "https://api.nuget.org/v3-flatcontainer/python/$v/python.$v.nupkg" "python.$v.zip"
    $x = Join-Path $Dl 'py_x'
    if (Test-Path $x) { Remove-Item -Recurse -Force $x }
    [IO.Compression.ZipFile]::ExtractToDirectory($f, $x)
    $dest = "$Tools\python"
    if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
    Move-Item (Join-Path $x 'tools') $dest
    Remove-Item -Recurse -Force $x
    Invoke-Quiet "$dest\python.exe" @('-m', 'ensurepip', '--default-pip') | Out-Null
    foreach ($n in 'pip', 'pip3') { Set-Content -Encoding ASCII "$dest\$n.cmd" '@"%~dp0python.exe" -m pip %*' }
    "python $v"
} }

$Defs.node = @{ Test = { Test-Path "$Tools\node\node.exe" }; Run = {
    $r = (Get-Json 'https://nodejs.org/dist/index.json') | Where-Object { $_.lts } | Select-Object -First 1
    $v = $r.version
    $dest = "$Tools\node"
    Expand-Into (Get-File "https://nodejs.org/dist/$v/node-$v-win-x64.zip" "node-$v.zip") $dest
    # TypeScript preinstalled, so TS projects build offline
    $env:Path = "$dest;$env:Path"
    Invoke-Quiet "$dest\npm.cmd" @('install', '-g', '--prefix', $dest, 'typescript') | Out-Null
    if (-not (Test-Path "$dest\tsc.cmd")) { throw 'npm could not install typescript' }
    "node $v"
} }

$Defs.go = @{ Test = { Test-Path "$Tools\go\bin\go.exe" }; Run = {
    $r = (Get-Json 'https://go.dev/dl/?mode=json') | Where-Object { $_.stable } | Select-Object -First 1
    $fn = ($r.files | Where-Object { $_.os -eq 'windows' -and $_.arch -eq 'amd64' -and $_.kind -eq 'archive' } | Select-Object -First 1).filename
    Expand-Into (Get-File "https://go.dev/dl/$fn" $fn) "$Tools\go"
    $r.version
} }

$Defs.kotlin = @{ Test = { Test-Path "$Tools\kotlin\bin\kotlinc.bat" }; Run = {
    $a = Get-GhAsset 'JetBrains/kotlin' '^kotlin-compiler-[\d.]+\.zip$'
    Expand-Into (Get-File $a.browser_download_url $a.name) "$Tools\kotlin"
    # the extension-less files are bash scripts; kavsh would pick them over the .bat
    Get-ChildItem "$Tools\kotlin\bin" -File | Where-Object { $_.Extension -eq '' } | Remove-Item -Force
    $a.name
} }

$Defs.ruby = @{ Test = { Test-Path "$Tools\ruby\bin\ruby.exe" }; Run = {
    $a = Get-GhAsset 'oneclick/rubyinstaller2' '^rubyinstaller-[\d.]+-\d+-x64\.7z$'
    Expand-Into (Get-File $a.browser_download_url $a.name) "$Tools\ruby"
    $a.name
} }

$Defs.php = @{ Test = { Test-Path "$Tools\php\php.exe" }; Run = {
    $rels = Get-Json 'https://windows.php.net/downloads/releases/releases.json'
    $best = $rels.PSObject.Properties.Name | Sort-Object { VerKey $_ } | Select-Object -Last 1
    $rel = $rels.$best
    $key = $rel.PSObject.Properties.Name | Where-Object { $_ -like 'nts-*-x64' } | Select-Object -First 1
    $fn = $rel.$key.zip.path
    $dest = "$Tools\php"
    Expand-Into (Get-File "https://windows.php.net/downloads/releases/$fn" $fn) $dest $false
    $ini = "$dest\php.ini-development"
    if ((Test-Path $ini) -and -not (Test-Path "$dest\php.ini")) {
        $s = Get-Content -Raw $ini
        $s = $s.Replace(';extension_dir = "ext"', 'extension_dir = "ext"')
        foreach ($e in 'curl', 'mbstring', 'openssl', 'pdo_sqlite', 'sqlite3', 'fileinfo') { $s = $s.Replace(";extension=$e", "extension=$e") }
        Set-Content -Encoding UTF8 "$dest\php.ini" $s
    }
    # PHP needs the newest VC++ runtime: app-local copy (allowed by Microsoft)
    foreach ($d in 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll') {
        $sys = Join-Path $env:SystemRoot "System32\$d"
        if (Test-Path $sys) { Copy-Item $sys $dest }
    }
    $fn
} }

$Defs.dart = @{ Test = { Test-Path "$Tools\dart\bin\dart.exe" }; Run = {
    $fn = 'dartsdk-windows-x64-release.zip'
    Expand-Into (Get-File "https://storage.googleapis.com/dart-archive/channels/stable/release/latest/sdk/$fn" $fn) "$Tools\dart"
    "dart " + (Get-Content "$Tools\dart\version").Trim()
} }

$Defs.lua = @{ Test = { Test-Path "$Tools\lua\lua.exe" }; Run = {
    $page = Get-Text 'https://sourceforge.net/projects/luabinaries/files/'
    $vers = [regex]::Matches($page, '/files/(5\.\d+\.\d+)/') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique { VerKey $_ } -Descending
    foreach ($v in $vers) {
        $fn = "lua-${v}_Win64_bin.zip"
        try {
            $f = Get-File "https://sourceforge.net/projects/luabinaries/files/$v/Tools%20Executables/$fn/download" $fn
            [IO.Compression.ZipFile]::OpenRead($f).Dispose()
        } catch {
            Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $Dl $fn)
            continue
        }
        $dest = "$Tools\lua"
        Expand-Into $f $dest $false
        Get-ChildItem $dest -File | ForEach-Object {
            if ($_.Name -match '^lua(\d+)\.exe$') { Copy-Item $_.FullName "$dest\lua.exe" }
            if ($_.Name -match '^luac(\d+)\.exe$') { Copy-Item $_.FullName "$dest\luac.exe" }
        }
        return "lua $v"
    }
    throw 'no lua found'
} }

$Defs.busybox = @{ Test = { Test-Path "$Tools\busybox\busybox.exe" }; Run = {
    $dest = "$Tools\busybox"
    New-Item -ItemType Directory -Force $dest | Out-Null
    $f = Get-File 'https://frippery.org/files/busybox/busybox64u.exe' 'busybox64u.exe'
    # busybox picks the applet from its own file name
    foreach ($n in 'busybox', 'bash', 'sh') { Copy-Item -Force $f "$dest\$n.exe" }
    'busybox-w32'
} }

$Defs.dotnet = @{ Test = { Test-Path "$Tools\dotnet\dotnet.exe" }; Run = {
    $dest = "$Tools\dotnet"
    $ps1 = Get-File 'https://dot.net/v1/dotnet-install.ps1' 'dotnet-install.ps1'
    Invoke-Quiet 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $ps1, '-Channel', 'LTS', '-InstallDir', $dest, '-NoPath') | Out-Null
    if (-not (Test-Path "$dest\dotnet.exe")) { throw 'dotnet-install failed' }
    'dotnet ' + (& "$dest\dotnet.exe" --version)
} }

$Defs.rust = @{ Test = { Test-Path "$Tools\rust\cargo\bin\rustc.exe" }; Run = {
    $base = "$Tools\rust"
    $env:RUSTUP_HOME = "$base\rustup"
    $env:CARGO_HOME = "$base\cargo"
    $init = Get-File 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe' 'rustup-init.exe'
    Invoke-Quiet $init @('-y', '--no-modify-path', '--profile', 'minimal', '--default-host', 'x86_64-pc-windows-gnu', '--default-toolchain', 'stable-x86_64-pc-windows-gnu', '-c', 'rustfmt') | Out-Null
    if (-not (Test-Path "$base\cargo\bin\rustc.exe")) { throw 'rustup failed' }
    & "$base\cargo\bin\rustc.exe" --version
} }

# ---------------------------------------------------------------- versions (for -Check)
# Ver: what is installed; Latest: what Run would install now (same text as Run returns)

$Defs.jdk.Dir = { Join-Path $Root 'jdk' }
$Defs.jdk.Ver = { (Get-Content (Join-Path $Root 'jdk\release') | Where-Object { $_ -like 'JAVA_VERSION=*' }) -replace '.*="?([^"]+)"?', '$1' }
$Defs.jdk.Latest = {
    $lts = (Get-Json 'https://api.adoptium.net/v3/info/available_releases').most_recent_lts
    "Temurin " + @(Get-Json "https://api.adoptium.net/v3/assets/latest/$lts/hotspot?architecture=x64&image_type=jdk&os=windows&vendor=eclipse")[0].release_name
}
$Defs.mingw.Ver = { Get-Out "$Tools\mingw\bin\gcc.exe" @('-dumpfullversion') }
$Defs.mingw.Latest = { (Get-GhAsset 'brechtsanders/winlibs_mingw' '^winlibs-x86_64-posix-seh-gcc-[\d.]+-mingw-w64msvcrt-[\d.]+-r\d+\.zip$' $false).name }
$Defs.python.Ver = { Get-Out "$Tools\python\python.exe" @('--version') }
$Defs.python.Latest = { 'python ' + ((Get-Json 'https://api.nuget.org/v3-flatcontainer/python/index.json').versions | Where-Object { $_ -match '^\d+\.\d+\.\d+$' } | Sort-Object { VerKey $_ } | Select-Object -Last 1) }
$Defs.node.Ver = { Get-Out "$Tools\node\node.exe" @('--version') }
$Defs.node.Latest = { 'node ' + ((Get-Json 'https://nodejs.org/dist/index.json') | Where-Object { $_.lts } | Select-Object -First 1).version }
$Defs.go.Ver = { Get-Content "$Tools\go\VERSION" -TotalCount 1 }
$Defs.go.Latest = { ((Get-Json 'https://go.dev/dl/?mode=json') | Where-Object { $_.stable } | Select-Object -First 1).version }
$Defs.kotlin.Ver = { if (Test-Path "$Tools\kotlin\build.txt") { Get-Content "$Tools\kotlin\build.txt" -TotalCount 1 } }
$Defs.kotlin.Latest = { (Get-GhAsset 'JetBrains/kotlin' '^kotlin-compiler-[\d.]+\.zip$').name }
$Defs.ruby.Ver = { Get-Out "$Tools\ruby\bin\ruby.exe" @('--version') }
$Defs.ruby.Latest = { (Get-GhAsset 'oneclick/rubyinstaller2' '^rubyinstaller-[\d.]+-\d+-x64\.7z$').name }
$Defs.php.Ver = { (Get-Out "$Tools\php\php.exe" @('-v')) -split "`n" | Select-Object -First 1 }
$Defs.php.Latest = {
    $rels = Get-Json 'https://windows.php.net/downloads/releases/releases.json'
    $best = $rels.PSObject.Properties.Name | Sort-Object { VerKey $_ } | Select-Object -Last 1
    'php ' + $rels.$best.version
}
$Defs.dart.Ver = { Get-Content "$Tools\dart\version" -TotalCount 1 }
$Defs.dart.Latest = { 'dart ' + (Get-Json 'https://storage.googleapis.com/dart-archive/channels/stable/release/latest/VERSION').version }
$Defs.lua.Ver = { Get-Out "$Tools\lua\lua.exe" @('-v') }
$Defs.lua.Latest = {
    $page = Get-Text 'https://sourceforge.net/projects/luabinaries/files/'
    'lua ' + ([regex]::Matches($page, '/files/(5\.\d+\.\d+)/') | ForEach-Object { $_.Groups[1].Value } | Sort-Object { VerKey $_ } | Select-Object -Last 1)
}
$Defs.dotnet.Ver = { Get-Out "$Tools\dotnet\dotnet.exe" @('--version') }
$Defs.dotnet.Latest = {
    foreach ($u in 'https://builds.dotnet.microsoft.com/dotnet/Sdk/LTS/latest.version', 'https://dotnetcli.azureedge.net/dotnet/Sdk/LTS/latest.version') {
        try { return 'dotnet ' + (((Get-Text $u) -split "`n" | Where-Object { $_.Trim() }) | Select-Object -Last 1).Trim() } catch { }
    }
}
$Defs.rust.Ver = { Get-Out "$Tools\rust\cargo\bin\rustc.exe" @('--version') }
$Defs.rust.Latest = {
    $env:RUSTUP_HOME = "$Tools\rust\rustup"; $env:CARGO_HOME = "$Tools\rust\cargo"
    $o = Get-Out "$Tools\rust\cargo\bin\rustup.exe" @('check')
    $l = ($o -split "`n" | Where-Object { $_ -match '^stable' } | Select-Object -First 1)
    if ($l -match '->\s*(\d+\.\d+\.\d+)') { "rustc $($Matches[1])" } elseif ($l -match ':\s*(\d+\.\d+\.\d+)') { "rustc $($Matches[1])" }
}

function Tool-Dir($n) { if ($n -eq 'jdk') { Join-Path $Root 'jdk' } else { Join-Path $Tools $n } }

# ---------------------------------------------------------------- main

if ($Check) {
    # one line per installed tool: CHECK <tab> name <tab> installed <tab> newest
    $names = if ($Names) { $Names } else { @($Defs.Keys) }
    foreach ($n in $names) {
        $d = $Defs[$n]
        if (-not $d -or -not (& $d.Test)) { continue }
        $mark = Join-Path (Tool-Dir $n) '.kav-version'
        $have = ''
        if (Test-Path $mark) { $have = (Get-Content $mark -TotalCount 1) }
        if (-not $have -and $d.Ver) { try { $have = [string](& $d.Ver) } catch { } }
        $new = ''
        if ($d.Latest) { try { $new = [string](& $d.Latest) } catch { } }
        Write-Output ("CHECK`t{0}`t{1}`t{2}" -f $n, ($have -replace '\s+', ' ').Trim(), ($new -replace '\s+', ' ').Trim())
    }
    exit 0
}

$todo = if ($Names) { $Names | ForEach-Object { $_.ToLower() } } else { @($Defs.Keys) }
$bad = $todo | Where-Object { -not $Defs.Contains($_) }
if ($bad) { Write-Host "unknown: $($bad -join ', ')   (known: $($Defs.Keys -join ' '))" -ForegroundColor Red; exit 2 }

Write-Host "KavIDE tools -> $Root   (no admin rights needed)" -ForegroundColor Cyan
$failed = 0
foreach ($n in $todo) {
    $d = $Defs[$n]
    if (-not $Force -and (& $d.Test)) { Write-Host ("{0,-8} already there" -f $n) -ForegroundColor DarkGray; continue }
    Write-Host ("{0,-8} installing ..." -f $n)
    try {
        $script:Fetched = @()
        $v = & $d.Run
        # remember the version for update checks, drop the downloaded archives
        try { Set-Content -Encoding UTF8 (Join-Path (Tool-Dir $n) '.kav-version') ([string]$v) } catch { }
        foreach ($f in $script:Fetched) { Remove-Item -Force -ErrorAction SilentlyContinue $f }
        Write-Host ("{0,-8} OK   {1}" -f $n, $v) -ForegroundColor Green
    } catch {
        $failed++
        Write-Host ("{0,-8} FAIL {1}" -f $n, $_.Exception.Message) -ForegroundColor Red
    }
}
if ($failed) { Write-Host "$failed failed - run it again to retry only the missing ones." -ForegroundColor Yellow; exit 1 }
Write-Host 'Done. KavIDE uses the new tools right away (restart other programs that should see them).' -ForegroundColor Cyan
