# jot installer — Windows (PowerShell 5+)
#
# Usage:
#   irm jot.mindlog.today/install.ps1 | iex
#   $env:JOT_VERSION='v0.1.0'; irm jot.mindlog.today/install.ps1 | iex
#
# Env vars:
#   JOT_VERSION       release tag (default: latest)
#   JOT_INSTALL_DIR   install dir (default: $env:LOCALAPPDATA\Programs\jot)
#   JOT_REPO          repo slug (default: jacquesh82/jot)
#   JOT_NO_MODIFY_PATH=1  skip adding install dir to user PATH

[CmdletBinding()]
param(
    [string]$Version    = $env:JOT_VERSION,
    [string]$InstallDir = $env:JOT_INSTALL_DIR,
    [string]$Repo       = $env:JOT_REPO,
    [switch]$NoModifyPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (-not $Repo)    { $Repo    = 'jacquesh82/jot' }
if (-not $Version) { $Version = 'latest' }
if (-not $InstallDir) { $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\jot' }
if ($env:JOT_NO_MODIFY_PATH) { $NoModifyPath = $true }

$BinName = 'jot.exe'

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
        # Force TLS 1.2 on older PowerShell
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $resp = Invoke-RestMethod -Uri $api -UseBasicParsing -Headers @{ 'User-Agent' = 'jot-installer' }
        if (-not $resp.tag_name) { Fail "could not parse release info from $api" }
        return $resp.tag_name
    }
    catch {
        Fail "could not resolve latest version: $_"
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
    # Update current session too
    $env:Path = "$env:Path;$dir"
    Write-Ok "added $dir to user PATH"
    Write-Warn2 "open a new terminal for the PATH change to take effect"
}

# ── Main ─────────────────────────────────────────────────────────────────────
$arch = Detect-Arch
Write-Info "detected: windows/$arch"

$Version = Resolve-Version $Version
Write-Info "version:  $Version"

# Map arch → asset
switch ($arch) {
    'x86_64' { $asset = 'jot-windows-x86_64.exe' }
    'arm64'  { $asset = 'jot-windows-aarch64.exe' }
    default  { Fail "no prebuilt binary for windows/$arch" }
}

$url = "https://github.com/$Repo/releases/download/$Version/$asset"

Write-Info "asset:    $asset"
Write-Info "target:   $InstallDir\$BinName"

# Create install dir
try {
    if (-not (Test-Path $InstallDir)) {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    }
}
catch {
    Fail "cannot create $InstallDir : $_"
}

# Download to temp then move (atomic-ish)
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("jot-install-{0}.exe" -f ([guid]::NewGuid()))
Write-Info "downloading $url"

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    # Invoke-WebRequest streams to file and is broadly available (PS 5+)
    $ProgressPreference = 'Continue'
    Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing -Headers @{ 'User-Agent' = 'jot-installer' }
}
catch {
    if (Test-Path $tmp) { Remove-Item $tmp -Force -ErrorAction SilentlyContinue }
    Fail "download failed: $_"
}

# Sanity check: shouldn't be tiny / HTML
$size = (Get-Item $tmp).Length
if ($size -lt 1024) {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    Fail "downloaded file is suspiciously small ($size bytes) — asset may be missing for $Version"
}
$head = Get-Content -Path $tmp -TotalCount 1 -ErrorAction SilentlyContinue
if ($head -and $head[0] -match '^<') {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    Fail "downloaded file looks like HTML (asset missing for windows/$arch at $Version)"
}

# Unblock (clear MOTW so SmartScreen doesn't nag)
try { Unblock-File -Path $tmp -ErrorAction SilentlyContinue } catch { }

# Move into place, replacing any existing binary
$dest = Join-Path $InstallDir $BinName
try {
    if (Test-Path $dest) { Remove-Item $dest -Force }
    Move-Item -Path $tmp -Destination $dest -Force
}
catch {
    Fail "could not install to $dest : $_"
}

Write-Ok "installed jot $Version -> $dest"

Add-ToUserPath $InstallDir

# Smoke test
$found = Get-Command jot -ErrorAction SilentlyContinue
if ($found -and $found.Source -ieq $dest) {
    Write-Ok "jot is on PATH"
}
elseif (-not $found) {
    Write-Warn2 "jot is not on PATH yet — open a new terminal or run: $dest"
}
else {
    Write-Warn2 "another 'jot' is shadowing yours at $($found.Source)"
}

Write-Host ""
Write-Host "> jot serve       # start the server" -ForegroundColor DarkGray
Write-Host "> jot tui         # interactive TUI"  -ForegroundColor DarkGray
Write-Host "> jot --help"                          -ForegroundColor DarkGray
Write-Host ""
