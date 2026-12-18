<#
.SYNOPSIS
    Memulihkan database ZeroPass dari backup.

.DESCRIPTION
    Jalankan di Optiplex sebagai Administrator:

        powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\restore.ps1"

    Tanpa -File, skrip menampilkan daftar backup untuk dipilih. Langkahnya:
      1. Menghentikan task ZeroPass.
      2. zeropass.exe restore: memverifikasi backup, menyimpan database sekarang sebagai
         backup "pre-restore" (jadi restore bisa dibatalkan), lalu mengganti database.
      3. Menyalakan task lagi dan memeriksa server.

    Catatan: backup berisi data terenkripsi. Setelah restore, buka vault dengan master
    password yang berlaku SAAT backup itu dibuat.
#>
#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    # Nama file di folder backups, atau path lengkap ke file backup.
    [string]$File = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$InstallDir = Join-Path $env:ProgramFiles 'ZeroPass'
$DataDir    = Join-Path $env:ProgramData 'ZeroPass'
$ConfigPath = Join-Path $DataDir 'config.toml'
$Exe        = Join-Path $InstallDir 'zeropass.exe'
$TaskName   = 'ZeroPass'

function Fail($msg) { Write-Host "`nGAGAL: $msg" -ForegroundColor Red; exit 1 }

if (-not (Test-Path $Exe)) { Fail "ZeroPass belum terpasang ($Exe tidak ada)." }

if (-not $File) {
    $list = @(& $Exe --config $ConfigPath backups)
    if ($LASTEXITCODE -ne 0) { Fail 'Tidak bisa membaca daftar backup.' }
    if ($list.Count -eq 0) { Fail 'Belum ada backup.' }
    Write-Host 'Backup tersedia (terbaru di atas, waktu UTC):'
    for ($i = 0; $i -lt $list.Count; $i++) { Write-Host ("  [{0,2}] {1}" -f ($i + 1), $list[$i]) }
    $choice = Read-Host 'Nomor backup yang dipulihkan'
    $n = 0
    if (-not [int]::TryParse($choice, [ref]$n) -or $n -lt 1 -or $n -gt $list.Count) { Fail 'Pilihan tidak valid.' }
    $File = ($list[$n - 1] -split "`t")[0]
}

Write-Host ''
Write-Host "Database ZeroPass akan diganti dengan: $File" -ForegroundColor Yellow
Write-Host 'Entri yang dibuat setelah backup itu akan hilang (database sekarang tetap disimpan sebagai backup pre-restore).'
$confirm = Read-Host "Ketik PULIHKAN untuk melanjutkan"
if ($confirm -cne 'PULIHKAN') { Write-Host 'Dibatalkan.'; exit 0 }

Write-Host "`n==> Menghentikan server"
# Updater tidak boleh berjalan bersamaan dengan restore.
Disable-ScheduledTask -TaskName 'ZeroPass Updater' -ErrorAction SilentlyContinue | Out-Null
Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
Get-Process -Name zeropass -ErrorAction SilentlyContinue | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue
if (Get-Process -Name zeropass -ErrorAction SilentlyContinue) { Fail 'zeropass.exe masih berjalan.' }

Write-Host '==> Memulihkan'
& $Exe --config $ConfigPath restore $File
$code = $LASTEXITCODE

Write-Host '==> Menyalakan server lagi'
Start-ScheduledTask -TaskName $TaskName
Enable-ScheduledTask -TaskName 'ZeroPass Updater' -ErrorAction SilentlyContinue | Out-Null
if ($code -ne 0) { Fail 'Restore gagal; database TIDAK diubah. Server dinyalakan lagi dengan data lama.' }

$port = 8743
$m = Select-String -Path $ConfigPath -Pattern '^\s*listen\s*=\s*"[^"]*:(\d+)"' -ErrorAction SilentlyContinue
if ($m) { $port = [int]$m.Matches[0].Groups[1].Value }
for ($i = 0; $i -lt 30; $i++) {
    try {
        if ((Invoke-WebRequest "http://127.0.0.1:$port/api/health" -UseBasicParsing -TimeoutSec 5).StatusCode -eq 200) {
            Write-Host "`nSelesai. Buka vault lagi di browser." -ForegroundColor Green
            exit 0
        }
    } catch { }
    Start-Sleep -Seconds 1
}
Fail "Server belum merespons. Lihat log di $DataDir\logs"
