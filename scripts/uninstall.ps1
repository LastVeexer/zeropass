<#
.SYNOPSIS
    Menghapus ZeroPass dari Windows.

.DESCRIPTION
    Default: menghentikan dan menghapus task, mematikan tailscale serve, menghapus program
    dan akun "zeropass". DATA TIDAK DIHAPUS (C:\ProgramData\ZeroPass tetap ada, termasuk backup).

    Untuk menghapus data juga (vault tidak bisa dikembalikan, kecuali Anda punya salinan backup):

        powershell -ExecutionPolicy Bypass -File .\uninstall.ps1 -RemoveData
#>
#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    [switch]$RemoveData
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$InstallDir  = Join-Path $env:ProgramFiles 'ZeroPass'
$DataDir     = Join-Path $env:ProgramData 'ZeroPass'
$TaskName    = 'ZeroPass'
$ServiceUser = 'zeropass'

if ($RemoveData) {
    Write-Host "PERINGATAN: $DataDir (database vault dan SEMUA backup) akan dihapus permanen." -ForegroundColor Red
    if ((Read-Host 'Ketik HAPUS untuk melanjutkan') -cne 'HAPUS') { Write-Host 'Dibatalkan.'; exit 0 }
}

Write-Host '==> Task Scheduler'
foreach ($t in @('ZeroPass Updater')) {
    if (Get-ScheduledTask -TaskName $t -ErrorAction SilentlyContinue) {
        Stop-ScheduledTask -TaskName $t -ErrorAction SilentlyContinue
        Unregister-ScheduledTask -TaskName $t -Confirm:$false
    }
}
Get-Process -Name zeropass-updater -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
}
Get-Process -Name zeropass -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

Write-Host '==> tailscale serve'
$cmd = Get-Command tailscale -ErrorAction SilentlyContinue
$ts = if ($cmd) { $cmd.Source } else { Join-Path $env:ProgramFiles 'Tailscale\tailscale.exe' }
if (Test-Path $ts) { & $ts serve --https=443 off 2>$null | Out-Null }

Write-Host '==> Program'
if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }

Write-Host "==> Akun '$ServiceUser'"
if (Get-LocalUser -Name $ServiceUser -ErrorAction SilentlyContinue) { Remove-LocalUser -Name $ServiceUser }
$hide = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
Remove-ItemProperty -Path $hide -Name $ServiceUser -ErrorAction SilentlyContinue

if ($RemoveData) {
    Write-Host '==> Data'
    if (Test-Path $DataDir) { Remove-Item -Recurse -Force $DataDir }
    Write-Host "`nZeroPass dan semua datanya sudah dihapus." -ForegroundColor Green
} else {
    Write-Host "`nZeroPass dihapus. Data tetap ada di $DataDir (hanya bisa dibaca Administrator)." -ForegroundColor Green
}
