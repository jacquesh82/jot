# jot installer — Windows (PowerShell 5+)
#
# Usage:
#   irm jot.mindlog.today/install.ps1 | iex
#   $env:JOT_VERSION='v0.1.0'; irm jot.mindlog.today/install.ps1 | iex
#   $env:JOT_COMPONENT='all'; irm jot.mindlog.today/install.ps1 | iex
#
# Components:
#   cli      jot CLI/TUI (default)
#   server   jot-server daemon
#   mcp      jot-mcp stdio bridge (for Claude Desktop/Code)
#   all      all three
#
# Env vars:
#   JOT_VERSION       release tag (default: latest)
#   JOT_INSTALL_DIR   install dir (default: $env:LOCALAPPDATA\Programs\jot)
#   JOT_COMPONENT     cli | server | mcp | all (default: cli)
#   JOT_REPO          repo slug (default: jacquesh82/jot)
#   JOT_NO_MODIFY_PATH=1  skip adding install dir to user PATH

[CmdletBinding()]
param(
    [string]$Version    = $env:JOT_VERSION,
    [string]$InstallDir = $env:JOT_INSTALL_DIR,
    [string]$Component  = $env:JOT_COMPONENT,
    [string]$Repo       = $env:JOT_REPO,
    [switch]$NoModifyPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (-not $Repo)       { $Repo       = 'jacquesh82/jot' }
if (-not $Version)    { $Version    = 'latest' }
if (-not $Component)  { $Component  = 'cli' }
if (-not $InstallDir) { $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\jot' }
if ($env:JOT_NO_MODIFY_PATH) { $NoModifyPath = $true }

# ── Output helpers ───────────────────────────────────────────────────────────
function Write-Info ($msg) { Write-Host "> $msg" -ForegroundColor Cyan }
function Write-Ok   ($msg) { Write-Host "OK  $msg" -ForegroundColor Green }
function Write-Warn2 ($msg) { Write-Host "!   $msg" -ForegroundColor Yellow }
function Fail ($msg) {
    Write-Host "error: $msg" -ForegroundColor Red
    exit 1
}

# ── Detect arch ──────────────────────────────────────────────────────────────
function Detect-Arch {
    $arch = $env:PROCESSOR_ARCHITECTURE
    if ($env:PROCESSOR_ARCHITEW6432) { $arch = $env:PROCESSOR_ARCHITEW6432 }
    switch ($arch) {
        'AMD64' { return 'x86_64' }
        'ARM64' { return 'arm64'  }
        'x86'   { return 'x86'    }
        default { Fail "unsupported arch: $arch" }
    }
}

# ── Resolve version ──────────────────────────────────────────────────────────
function Resolve-Version ([string]$tag) {
    if ($tag -ne 'latest') { return $tag }
    $api = "https://api.github.com/repos/$Repo/releases/latest"
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $resp = Invoke-RestMethod -Uri $api -UseBasicParsing -Headers @{ 'User-Agent' = 'jot-installer' }
        if (-not $resp.tag_name) { Fail "could not parse release info from $api" }
        return $resp.tag_name
    }
    catch {
        Fail "could not resolve latest version: $_"
    }
}

# ── Expand component selection ───────────────────────────────────────────────
# Returns an array of @{ Prefix='jot-server'; Bin='jot-server.exe' } entries.
function Expand-Components ([string]$comp) {
    switch ($comp) {
        'cli'    { return ,@{ Prefix='jot';        Bin='jot.exe' } }
        'server' { return ,@{ Prefix='jot-server'; Bin='jot-server.exe' } }
        'mcp'    { return ,@{ Prefix='jot-mcp';    Bin='jot-mcp.exe' } }
        'all'    {
            return @(
                @{ Prefix='jot';        Bin='jot.exe' },
                @{ Prefix='jot-server'; Bin='jot-server.exe' },
                @{ Prefix='jot-mcp';    Bin='jot-mcp.exe' }
            )
        }
        default  { Fail "unknown component: $comp (cli|server|mcp|all)" }
    }
}

# ── PATH management ──────────────────────────────────────────────────────────
function Add-ToUserPath ([string]$dir) {
    if ($NoModifyPath) { return }
    $current = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $current) { $current = '' }
    $parts = $current -split ';' | Where-Object { $_ -ne '' }
    if ($parts -contains $dir) { return }

    $new = ($parts + $dir) -join ';'
    [Environment]::SetEnvironmentVariable('Path', $new, 'User')
    $env:Path = "$env:Path;$dir"
    Write-Ok "added $dir to user PATH"
    Write-Warn2 "open a new terminal for the PATH change to take effect"
}

function Install-One ([hashtable]$entry, [string]$arch, [string]$version, [string]$installDir) {
    $prefix = $entry.Prefix
    $binName = $entry.Bin
    switch ($arch) {
        'x86_64' { $asset = "$prefix-windows-x86_64.exe" }
        'arm64'  { $asset = "$prefix-windows-aarch64.exe" }
        default  { Fail "no prebuilt binary for windows/$arch" }
    }

    $url = "https://github.com/$Repo/releases/download/$version/$asset"
    Write-Info "asset:    $asset"
    Write-Info "target:   $installDir\$binName"

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("jot-install-{0}.exe" -f ([guid]::NewGuid()))
    Write-Info "downloading $url"
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $ProgressPreference = 'Continue'
        Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing -Headers @{ 'User-Agent' = 'jot-installer' }
    }
    catch {
        if (Test-Path $tmp) { Remove-Item $tmp -Force -ErrorAction SilentlyContinue }
        Fail "download failed: $_"
    }

    $size = (Get-Item $tmp).Length
    if ($size -lt 1024) {
        Remove-Item $tmp -Force -ErrorAction SilentlyContinue
        Fail "downloaded file is suspiciously small ($size bytes) — asset may be missing for $version"
    }
    $head = Get-Content -Path $tmp -TotalCount 1 -ErrorAction SilentlyContinue
    if ($head -and $head[0] -match '^<') {
        Remove-Item $tmp -Force -ErrorAction SilentlyContinue
        Fail "downloaded file looks like HTML (asset missing for windows/$arch at $version)"
    }

    try { Unblock-File -Path $tmp -ErrorAction SilentlyContinue } catch { }

    $dest = Join-Path $installDir $binName
    try {
        if (Test-Path $dest) { Remove-Item $dest -Force }
        Move-Item -Path $tmp -Destination $dest -Force
    }
    catch {
        Fail "could not install to $dest : $_"
    }
    Write-Ok "installed $binName $version -> $dest"
}

# ── Main ─────────────────────────────────────────────────────────────────────
$arch = Detect-Arch
Write-Info "detected: windows/$arch"
Write-Info "component: $Component"

$Version = Resolve-Version $Version
Write-Info "version:  $Version"

try {
    if (-not (Test-Path $InstallDir)) {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    }
}
catch {
    Fail "cannot create $InstallDir : $_"
}

$entries = Expand-Components $Component
foreach ($e in $entries) {
    Install-One -entry $e -arch $arch -version $Version -installDir $InstallDir
}

Add-ToUserPath $InstallDir

# Smoke test on the first installed binary
$firstBin = ($entries[0].Bin) -replace '\.exe$',''
$found = Get-Command $firstBin -ErrorAction SilentlyContinue
if ($found) {
    $expected = Join-Path $InstallDir ($entries[0].Bin)
    if ($found.Source -ieq $expected) {
        Write-Ok "$firstBin is on PATH"
    } else {
        Write-Warn2 "another '$firstBin' is shadowing yours at $($found.Source)"
    }
}
else {
    Write-Warn2 "$firstBin is not on PATH yet — open a new terminal"
}

Write-Host ""
switch ($Component) {
    'cli'    { Write-Host "> jot --help" -ForegroundColor DarkGray }
    'server' { Write-Host "> jot-server serve" -ForegroundColor DarkGray }
    'mcp'    { Write-Host "> jot mcp install --target claude-desktop" -ForegroundColor DarkGray }
    'all'    {
        Write-Host "> jot --help"                                       -ForegroundColor DarkGray
        Write-Host "> jot-server serve"                                  -ForegroundColor DarkGray
        Write-Host "> jot mcp install --target claude-desktop"           -ForegroundColor DarkGray
    }
}
Write-Host ""
