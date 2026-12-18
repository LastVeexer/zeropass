<#
.SYNOPSIS
    Membangun paket instalasi ZeroPass di laptop.

.DESCRIPTION
    Dari root repo:

        powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1

    Hasil: dist\ZeroPass-<versi>\ berisi zeropass.exe (UI sudah tertanam), install.ps1,
    restore.ps1, uninstall.ps1, dan SHA256SUMS.txt. Salin folder itu ke Optiplex
    (flashdisk, Taildrop, atau folder berbagi) lalu jalankan install.ps1 di sana.

    Di M5, release.ps1 menggantikan langkah salin manual ini (rilis bertanda tangan + tombol update).
#>
[CmdletBinding()]
param(
    # Lewati test (lebih cepat; jangan dipakai untuk paket yang akan dipasang).
    [switch]$SkipTests,
    # Dipanggil oleh release.ps1 (versi di Cargo.toml sengaja diubah; tanpa peringatan).
    [switch]$FromRelease
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
$ScriptDir = $PSScriptRoot
if (-not $ScriptDir) { $ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path }
$Root = Split-Path -Parent $ScriptDir
Set-Location $Root

function Run([string]$what, [scriptblock]$cmd) {
    Write-Host "`n==> $what" -ForegroundColor Cyan
    & $cmd
    if ($LASTEXITCODE -ne 0) { Write-Host "GAGAL: $what" -ForegroundColor Red; exit 1 }
}

# --- Cek prasyarat (lihat docs/DEVELOPMENT.md) -----------------------------------
$missing = @()
foreach ($tool in @('cargo', 'rustup', 'node', 'npm', 'git')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { $missing += "Pasang '$tool' (lihat docs/DEVELOPMENT.md)" }
}
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    if (-not ((rustup target list --installed) -contains 'wasm32-unknown-unknown')) {
        $missing += 'rustup target add wasm32-unknown-unknown'
    }
}
$lock = Get-Content (Join-Path $Root 'Cargo.lock') -Raw
$wbNeed = [regex]::Match($lock, 'name = "wasm-bindgen"\r?\nversion = "([^"]+)"').Groups[1].Value
$wbHave = ''
if (Get-Command wasm-bindgen -ErrorAction SilentlyContinue) { $wbHave = ((wasm-bindgen --version) -replace '^wasm-bindgen\s+', '').Trim() }
if ($wbHave -ne $wbNeed) {
    $now = if ($wbHave) { " (terpasang: $wbHave)" } else { '' }
    $missing += "cargo install wasm-bindgen-cli --version $wbNeed --locked --force$now"
}
if ($missing.Count -gt 0) {
    Write-Host 'Prasyarat belum lengkap. Jalankan dulu:' -ForegroundColor Yellow
    $missing | ForEach-Object { Write-Host "    $_" -ForegroundColor Yellow }
    exit 1
}
Write-Host "Prasyarat OK (wasm-bindgen $wbNeed)" -ForegroundColor Green

if ((git status --porcelain) -and -not $SkipTests -and -not $FromRelease) {
    Write-Host 'Peringatan: ada perubahan yang belum di-commit.' -ForegroundColor Yellow
}

Push-Location web
try {
    Run 'npm ci' { npm ci --no-audit --no-fund }
    Run 'Build UI (WASM + SvelteKit)' { npm run build }
    if (-not $SkipTests) { Run 'Test UI' { npx vitest run } }
} finally { Pop-Location }

if (-not $SkipTests) { Run 'Test Rust' { cargo test --workspace } }

# rust-embed membaca web\build saat kompilasi; sentuh ui.rs supaya UI terbaru pasti ikut tertanam.
(Get-Item 'crates\zp-server\src\ui.rs').LastWriteTime = Get-Date
Run 'Build zeropass.exe + zeropass-updater.exe (release)' { cargo build --release -p zp-server --bin zeropass -p zp-updater --bin zeropass-updater }

$exe = Join-Path $Root 'target\release\zeropass.exe'
$version = ((& $exe --version) -replace '^zeropass\s+', '').Trim()
$out = Join-Path $Root "dist\ZeroPass-$version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item $exe $out
Copy-Item (Join-Path $Root 'target\release\zeropass-updater.exe') $out
foreach ($s in @('install.ps1', 'restore.ps1', 'uninstall.ps1', 'update.ps1')) { Copy-Item (Join-Path $ScriptDir $s) $out }

$sums = Get-ChildItem $out -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name
}
$sums | Set-Content (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii

$size = [math]::Round((Get-Item (Join-Path $out 'zeropass.exe')).Length / 1MB, 1)
Write-Host "`nSelesai: $out  (zeropass.exe $size MB)" -ForegroundColor Green
Write-Host 'Salin folder ini ke Optiplex lalu jalankan (PowerShell Administrator):'
Write-Host '    powershell -ExecutionPolicy Bypass -File .\install.ps1'
