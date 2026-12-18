<#
.SYNOPSIS
    Update atau rollback ZeroPass secara manual (cadangan bila tombol Update di aplikasi tidak bisa dipakai).

.DESCRIPTION
    Jalankan di PowerShell sebagai Administrator di Optiplex.

    Memasang rilis dari folder berisi manifest.json, manifest.sig, dan zip
    (hasil release.ps1 atau unduhan dari GitHub Release):

        powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\update.ps1" -Release D:\rilis\v0.2.1

    Kembali ke versi sebelumnya (exe di previous\ + database pra-update terakhir):

        powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\update.ps1" -Rollback

    Pemeriksaannya sama persis dengan tombol Update: tanda tangan Ed25519 + ML-DSA-65,
    anti-downgrade, SHA-256, health check, dan rollback otomatis. Lihat docs/UPDATE.md.
#>
#Requires -RunAsAdministrator
[CmdletBinding(DefaultParameterSetName = 'Release')]
param(
    [Parameter(ParameterSetName = 'Release', Mandatory = $true)]
    [string]$Release,
    [Parameter(ParameterSetName = 'Rollback', Mandatory = $true)]
    [switch]$Rollback
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$InstallDir = Join-Path $env:ProgramFiles 'ZeroPass'
$DataDir    = Join-Path $env:ProgramData 'ZeroPass'
$ConfigPath = Join-Path $DataDir 'config.toml'
$Updater    = Join-Path $InstallDir 'zeropass-updater.exe'

function Fail($msg) { Write-Host "`nGAGAL: $msg" -ForegroundColor Red; exit 1 }

if (-not (Test-Path $Updater)) { Fail "$Updater tidak ada. Jalankan install.ps1 versi M5 atau lebih baru." }
$port = 8743
$m = Select-String -Path $ConfigPath -Pattern '^\s*listen\s*=\s*"[^"]*:(\d+)"' -ErrorAction SilentlyContinue
if ($m) { $port = [int]$m.Matches[0].Groups[1].Value }

$common = @('--install-dir', $InstallDir, '--data-dir', $DataDir, '--config', $ConfigPath, '--task', 'ZeroPass', '--port', "$port")
if ($Rollback) {
    Write-Host '==> Rollback ke versi sebelumnya' -ForegroundColor Cyan
    & $Updater rollback @common
} else {
    $dir = (Resolve-Path $Release).Path
    foreach ($f in @('manifest.json', 'manifest.sig')) {
        if (-not (Test-Path (Join-Path $dir $f))) { Fail "$f tidak ada di $dir" }
    }
    Write-Host "==> Memasang rilis dari $dir" -ForegroundColor Cyan
    & $Updater apply --release-dir $dir @common
}
if ($LASTEXITCODE -ne 0) { Fail "Lihat $DataDir\updater\updater.log" }
Write-Host "`nSelesai." -ForegroundColor Green
