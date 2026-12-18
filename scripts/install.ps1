<#
.SYNOPSIS
    Memasang atau memperbarui ZeroPass di Windows (Dell Optiplex).

.DESCRIPTION
    Jalankan di PowerShell sebagai Administrator, dari folder hasil build.ps1:

        powershell -ExecutionPolicy Bypass -File .\install.ps1

    Yang dilakukan (aman dijalankan ulang untuk upgrade):
      1. Memeriksa Tailscale (harus login, MagicDNS + HTTPS aktif) dan mengambil nama host tailnet.
      2. Membuat akun Windows lokal khusus "zeropass" (tanpa hak admin, tidak bisa login interaktif).
      3. Menyalin zeropass.exe ke C:\Program Files\ZeroPass (versi lama disimpan di previous\).
      4. Membuat C:\ProgramData\ZeroPass (database, config, backup, log) dengan izin terbatas.
      5. Membuat config.toml jika belum ada.
      6. Mendaftarkan Task Scheduler "ZeroPass" (saat startup, restart otomatis jika gagal).
      7. Mendaftarkan task "ZeroPass Updater" (SYSTEM, tiap menit) untuk tombol Update (M5).
      8. Menjalankan "tailscale serve" (HTTPS 443 -> 127.0.0.1:8743) dan memeriksa semuanya.

    Lihat docs/DEPLOYMENT.md untuk penjelasan lengkap.
#>
#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    # Lokasi zeropass.exe yang akan dipasang (default: di sebelah skrip ini).
    [string]$ExePath = '',
    # Nama host tailnet, mis. optiplex.tail1234.ts.net. Kosong = dideteksi otomatis.
    [string]$TailnetHost = '',
    [int]$Port = 8743,
    # Repo GitHub tempat rilis diambil tombol Update (bagian [update] di config.toml).
    [string]$UpdateRepo = 'LastVeexer/zeropass'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

# Folder skrip ini. Di Windows PowerShell 5.1, $PSScriptRoot bisa kosong
# di dalam param(), jadi path default dihitung di sini.
$ScriptDir = $PSScriptRoot
if (-not $ScriptDir) { $ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path }
if (-not $ExePath) { $ExePath = Join-Path $ScriptDir 'zeropass.exe' }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$InstallDir  = Join-Path $env:ProgramFiles 'ZeroPass'
$DataDir     = Join-Path $env:ProgramData 'ZeroPass'
$ConfigPath  = Join-Path $DataDir 'config.toml'
$TaskName    = 'ZeroPass'
$UpdaterTask = 'ZeroPass Updater'
$ServiceUser = 'zeropass'

function Step($msg) { Write-Host "`n==> $msg" -ForegroundColor Cyan }
function Ok($msg)   { Write-Host "    OK  $msg" -ForegroundColor Green }
function Warn($msg) { Write-Host "    !!  $msg" -ForegroundColor Yellow }
function Fail($msg) { Write-Host "`nGAGAL: $msg" -ForegroundColor Red; exit 1 }

function Find-Tailscale {
    $cmd = Get-Command tailscale -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $p = Join-Path $env:ProgramFiles 'Tailscale\tailscale.exe'
    if (Test-Path $p) { return $p }
    return $null
}

# Status HTTP tanpa exception (PowerShell 5.1 melempar exception untuk 4xx/5xx).
function Get-HttpStatus([string]$Uri, [string]$Method = 'GET', [hashtable]$Headers = @{}) {
    try {
        $r = Invoke-WebRequest -Uri $Uri -Method $Method -Headers $Headers -UseBasicParsing -TimeoutSec 10
        return [int]$r.StatusCode
    } catch [System.Net.WebException] {
        if ($_.Exception.Response) { return [int]$_.Exception.Response.StatusCode }
        return 0
    } catch {
        if ($_.Exception.PSObject.Properties['Response'] -and $_.Exception.Response) {
            return [int]$_.Exception.Response.StatusCode
        }
        return 0
    }
}

# Menambah SID ke hak pengguna lokal (mis. SeBatchLogonRight) lewat secedit.
function Grant-UserRight([string]$Sid, [string[]]$Rights) {
    $tmp = Join-Path $env:TEMP ("zp-secedit-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $cfg = Join-Path $tmp 'cur.inf'
        secedit /export /cfg $cfg /areas USER_RIGHTS | Out-Null
        $lines = New-Object 'System.Collections.Generic.List[string]'
        foreach ($l in (Get-Content $cfg)) { $lines.Add($l) }
        $changed = $false
        foreach ($right in $Rights) {
            $idx = -1
            for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match "^$right\s*=") { $idx = $i } }
            if ($idx -ge 0) {
                if ($lines[$idx] -notmatch [regex]::Escape("*$Sid")) { $lines[$idx] = $lines[$idx] + ",*$Sid"; $changed = $true }
            } else {
                $pos = $lines.IndexOf('[Privilege Rights]')
                if ($pos -lt 0) { $lines.Add('[Privilege Rights]'); $pos = $lines.Count - 1 }
                $lines.Insert($pos + 1, "$right = *$Sid")
                $changed = $true
            }
        }
        if ($changed) {
            $new = Join-Path $tmp 'new.inf'
            $lines | Set-Content -Path $new -Encoding Unicode
            secedit /configure /db (Join-Path $tmp 'sec.sdb') /cfg $new /areas USER_RIGHTS | Out-Null
            if ($LASTEXITCODE -ne 0) { Fail "secedit gagal mengatur hak akun ($LASTEXITCODE)" }
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}

# ---------------------------------------------------------------------------
Step 'Memeriksa file dan Tailscale'
if (-not (Test-Path $ExePath)) { Fail "zeropass.exe tidak ditemukan di $ExePath" }
$version = (& $ExePath --version) -replace '^zeropass\s+', ''
if ($LASTEXITCODE -ne 0 -or -not $version) { Fail "$ExePath tidak bisa dijalankan" }
Ok "zeropass.exe versi $version"

$ts = Find-Tailscale
if (-not $ts) { Fail 'Tailscale belum terpasang. Pasang dari https://tailscale.com/download lalu login.' }
$status = & $ts status --json | Out-String | ConvertFrom-Json
if ($status.BackendState -ne 'Running') { Fail "Tailscale belum terhubung (status: $($status.BackendState)). Jalankan 'tailscale up'." }
if (-not $TailnetHost) { $TailnetHost = ([string]$status.Self.DNSName).TrimEnd('.') }
if (-not $TailnetHost -or $TailnetHost -notlike '*.ts.net') {
    Fail 'Nama host tailnet tidak terdeteksi. Aktifkan MagicDNS di admin console Tailscale, atau isi -TailnetHost.'
}
$TailnetHost = $TailnetHost.ToLowerInvariant()
Ok "Tailscale terhubung sebagai $TailnetHost"

# ---------------------------------------------------------------------------
Step 'Menghentikan versi lama (jika ada)'
# Updater dihentikan dulu supaya tidak memasang update di tengah instalasi.
if (Get-ScheduledTask -TaskName $UpdaterTask -ErrorAction SilentlyContinue) {
    Disable-ScheduledTask -TaskName $UpdaterTask -ErrorAction SilentlyContinue | Out-Null
    Stop-ScheduledTask -TaskName $UpdaterTask -ErrorAction SilentlyContinue
    Get-Process -Name zeropass-updater -ErrorAction SilentlyContinue | Wait-Process -Timeout 120 -ErrorAction SilentlyContinue
}
$existing = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($existing) {
    Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    Ok 'Task dihentikan'
}
$proc = Get-Process -Name zeropass -ErrorAction SilentlyContinue
if ($proc) {
    $proc | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue
    if (Get-Process -Name zeropass -ErrorAction SilentlyContinue) { Fail 'zeropass.exe masih berjalan. Tutup dulu lalu ulangi.' }
}

# ---------------------------------------------------------------------------
Step "Akun Windows khusus '$ServiceUser'"
# Password acak baru setiap kali install dijalankan. Password hanya disimpan oleh
# Task Scheduler (terenkripsi oleh Windows/LSA); tidak ada yang perlu mengingatnya.
# Catatan: mode S4U (tanpa password) ditolak Windows ("Access is denied") bila
# admin mendaftarkan task untuk akun lain, jadi task memakai mode Password.
$bytes = New-Object byte[] 32
[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
$plainPw = [Convert]::ToBase64String($bytes) + 'aA1!'
[Array]::Clear($bytes, 0, $bytes.Length)
$pw = ConvertTo-SecureString $plainPw -AsPlainText -Force
$user = Get-LocalUser -Name $ServiceUser -ErrorAction SilentlyContinue
if (-not $user) {
    $user = New-LocalUser -Name $ServiceUser -Password $pw -PasswordNeverExpires -UserMayNotChangePassword `
        -AccountNeverExpires -Description 'ZeroPass server. Jangan dihapus.'
    Ok 'Akun dibuat'
} else {
    Set-LocalUser -Name $ServiceUser -Password $pw -PasswordNeverExpires $true
    Enable-LocalUser -Name $ServiceUser
    Ok 'Akun sudah ada (password acak diperbarui)'
}
$sid = $user.SID.Value
# Sembunyikan dari layar login dan larang login interaktif/RDP; izinkan "log on as batch job" untuk task.
$hide = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
New-Item -Path $hide -Force | Out-Null
New-ItemProperty -Path $hide -Name $ServiceUser -Value 0 -PropertyType DWord -Force | Out-Null
Grant-UserRight -Sid $sid -Rights @('SeBatchLogonRight', 'SeDenyInteractiveLogonRight', 'SeDenyRemoteInteractiveLogonRight')
Ok 'Hak akun diatur (batch job saja)'

# ---------------------------------------------------------------------------
Step 'Menyalin program'
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$target = Join-Path $InstallDir 'zeropass.exe'
if (Test-Path $target) {
    $prev = Join-Path $InstallDir 'previous'
    New-Item -ItemType Directory -Force -Path $prev | Out-Null
    Copy-Item $target (Join-Path $prev 'zeropass.exe') -Force
    Ok 'Versi lama disimpan di previous\zeropass.exe'
}
if ((Resolve-Path $ExePath).Path -ne $target) { Copy-Item $ExePath $target -Force }
$updaterSrc = Join-Path (Split-Path -Parent $ExePath) 'zeropass-updater.exe'
$updaterExe = Join-Path $InstallDir 'zeropass-updater.exe'
if (Test-Path $updaterSrc) {
    if ((Resolve-Path $updaterSrc).Path -ne $updaterExe) { Copy-Item $updaterSrc $updaterExe -Force }
} else {
    Warn 'zeropass-updater.exe tidak ada di sebelah zeropass.exe; tombol Update tidak akan berfungsi.'
}
foreach ($s in @('restore.ps1', 'uninstall.ps1', 'update.ps1')) {
    $src = Join-Path $ScriptDir $s
    if (Test-Path $src) { Copy-Item $src (Join-Path $InstallDir $s) -Force }
}
Ok "Terpasang di $InstallDir"

# ---------------------------------------------------------------------------
Step 'Folder data dan izin'
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
# Hanya Administrators, SYSTEM, dan akun zeropass yang boleh membaca folder data.
# 1) Administrators jadi pemilik semua isi folder (memperbaiki file yang ACL-nya
#    rusak/kosong dari instalasi sebelumnya; butuh hak restore, dimiliki admin).
#    Lewat cmd agar pesan per-file (mis. "Access is denied" pada file yang ACL-nya
#    kosong) tidak tampil; langkah 3 tetap memperbaiki file tersebut.
cmd /c "icacls `"$DataDir`" /setowner *S-1-5-32-544 /T /C /Q >nul 2>&1"
# 2) ACL folder induk saja (tanpa /T): izin turunan (OI)(CI) berlaku untuk isinya.
& icacls $DataDir /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' "*${sid}:(OI)(CI)M" /Q | Out-Null
if ($LASTEXITCODE -ne 0) { Fail "icacls gagal ($LASTEXITCODE)" }
# 3) Semua file/folder di dalamnya: buang ACL eksplisit, pakai warisan dari induk.
if (Get-ChildItem -LiteralPath $DataDir -Force) {
    & icacls (Join-Path $DataDir '*') /reset /T /C /Q | Out-Null
    if ($LASTEXITCODE -ne 0) { Fail "icacls /reset gagal ($LASTEXITCODE)" }
}
# 4) Folder milik updater (status + log): hanya SYSTEM/Administrators yang menulis,
#    akun zeropass hanya membaca. Server tidak bisa memalsukan status updater.
$UpdaterDir = Join-Path $DataDir 'updater'
New-Item -ItemType Directory -Force -Path $UpdaterDir | Out-Null
& icacls $UpdaterDir /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' "*${sid}:(OI)(CI)RX" /Q | Out-Null
if ($LASTEXITCODE -ne 0) { Fail "icacls updater gagal ($LASTEXITCODE)" }
if (Get-ChildItem -LiteralPath $UpdaterDir -Force) {
    & icacls (Join-Path $UpdaterDir '*') /reset /T /C /Q | Out-Null
}
Ok "$DataDir (Administrators, SYSTEM, $ServiceUser)"

if (-not (Test-Path $ConfigPath)) {
    $cfg = @"
# Konfigurasi ZeroPass. Lihat docs/ARCHITECTURE.md bagian "Konfigurasi".
listen = "127.0.0.1:$Port"
allowed_hosts = ["$TailnetHost"]
data_dir = '$DataDir'
session_idle_minutes = 30
session_absolute_hours = 12
require_setup_token = true
trash_retention_days = 30
backup_retention_days = 30
# backup_dir = 'D:\ZeroPass-Backup'   # opsional: simpan backup di disk lain

[update]
repo = "$UpdateRepo"
"@
    [IO.File]::WriteAllText($ConfigPath, $cfg, (New-Object Text.UTF8Encoding $false))
    Ok "config.toml dibuat"
} else {
    $text = Get-Content $ConfigPath -Raw
    if ($text -notmatch [regex]::Escape($TailnetHost)) {
        Warn "config.toml sudah ada tetapi tidak berisi $TailnetHost di allowed_hosts. Periksa manual."
    } else {
        Ok 'config.toml sudah ada'
    }
    if ($UpdateRepo -and $text -notmatch '(?m)^\[update\]') {
        $add = "`r`n[update]`r`nrepo = `"$UpdateRepo`"`r`n"
        [IO.File]::WriteAllText($ConfigPath, $text.TrimEnd() + "`r`n" + $add, (New-Object Text.UTF8Encoding $false))
        Ok "Bagian [update] ditambahkan (repo $UpdateRepo)"
    }
}
# config.toml: akun zeropass hanya boleh membaca (server tidak pernah menulis config,
# dan updater yang berjalan sebagai SYSTEM tidak boleh dibelokkan lewat config).
& icacls $ConfigPath /inheritance:r /grant:r '*S-1-5-32-544:F' '*S-1-5-18:F' "*${sid}:R" /Q | Out-Null
if ($LASTEXITCODE -ne 0) { Fail "icacls config.toml gagal ($LASTEXITCODE)" }

# ---------------------------------------------------------------------------
Step 'Task Scheduler'
$action = New-ScheduledTaskAction -Execute $target -Argument "--config `"$ConfigPath`"" -WorkingDirectory $DataDir
$trigger = New-ScheduledTaskTrigger -AtStartup
$trigger.Delay = 'PT30S'   # beri waktu Tailscale dan jaringan siap
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable `
    -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -MultipleInstances IgnoreNew
try {
    Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
        -User "$env:COMPUTERNAME\$ServiceUser" -Password $plainPw -RunLevel Limited `
        -Description "ZeroPass $version password manager (127.0.0.1:$Port)" -Force | Out-Null
} catch {
    Fail ("Gagal mendaftarkan task: $($_.Exception.Message) " +
        "Jika kebijakan 'Network access: Do not allow storage of passwords and credentials' aktif, matikan dulu.")
} finally {
    $plainPw = $null
}
Start-ScheduledTask -TaskName $TaskName

if (Test-Path $updaterExe) {
    # Updater: SYSTEM, tiap menit (keluar seketika jika tidak ada permintaan update).
    # Tanpa -RepetitionDuration = berulang tanpa batas di Windows 10/11.
    $uArgs = "run --install-dir `"$InstallDir`" --data-dir `"$DataDir`" --config `"$ConfigPath`" --task `"$TaskName`" --port $Port"
    $uAction = New-ScheduledTaskAction -Execute $updaterExe -Argument $uArgs -WorkingDirectory $InstallDir
    $uTriggers = @(
        (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(1) -RepetitionInterval (New-TimeSpan -Minutes 1)),
        (New-ScheduledTaskTrigger -AtStartup)
    )
    $uPrincipal = New-ScheduledTaskPrincipal -UserId 'S-1-5-18' -LogonType ServiceAccount -RunLevel Highest
    $uSettings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable `
        -ExecutionTimeLimit (New-TimeSpan -Minutes 30) -MultipleInstances IgnoreNew
    Register-ScheduledTask -TaskName $UpdaterTask -Action $uAction -Trigger $uTriggers -Principal $uPrincipal `
        -Settings $uSettings -Description 'ZeroPass: memasang update bertanda tangan bila diminta dari aplikasi' -Force | Out-Null
    Enable-ScheduledTask -TaskName $UpdaterTask | Out-Null
    Ok "Task '$UpdaterTask' terdaftar (SYSTEM, tiap menit)"
}
Ok "Task '$TaskName' terdaftar dan dijalankan"

Step 'Menunggu server siap'
$up = $false
for ($i = 0; $i -lt 30; $i++) {
    if ((Get-HttpStatus "http://127.0.0.1:$Port/api/health") -eq 200) { $up = $true; break }
    Start-Sleep -Seconds 1
}
if (-not $up) {
    $info = Get-ScheduledTaskInfo -TaskName $TaskName
    Fail ("Server tidak merespons. Hasil task terakhir: 0x{0:X}. Lihat log di {1}\logs" -f $info.LastTaskResult, $DataDir)
}
Ok "http://127.0.0.1:$Port/api/health"

# ---------------------------------------------------------------------------
Step 'tailscale serve (HTTPS)'
& $ts serve --bg --yes --https=443 "http://127.0.0.1:$Port" | Out-Host
if ($LASTEXITCODE -ne 0) {
    Fail 'tailscale serve gagal. Pastikan "HTTPS Certificates" aktif di admin console Tailscale (DNS).'
}
$base = "https://$TailnetHost"
$ok = $false
for ($i = 0; $i -lt 20; $i++) {
    if ((Get-HttpStatus "$base/api/health") -eq 200) { $ok = $true; break }
    Start-Sleep -Seconds 2   # sertifikat pertama bisa butuh beberapa detik
}
if (-not $ok) { Fail "$base/api/health tidak bisa dibuka. Cek 'tailscale serve status'." }
Ok "$base/api/health"

# Cek Host + Origin lewat tailscale serve: POST tanpa sesi harus 401, bukan 403.
$code = Get-HttpStatus "$base/api/logout" 'POST' @{ Origin = $base }
if ($code -eq 401) {
    Ok 'Cek Host/Origin lewat tailscale serve lulus'
} elseif ($code -eq 403) {
    Fail "Server menolak request dari $base (403). Periksa allowed_hosts di $ConfigPath lalu jalankan ulang."
} else {
    Warn "Cek Origin memberi status $code (diharapkan 401). Laporkan jika login bermasalah."
}

# ---------------------------------------------------------------------------
Write-Host ''
Write-Host "ZeroPass $version siap di: $base" -ForegroundColor Green
$tokenFile = Join-Path $DataDir 'setup-token.txt'
if (Test-Path $tokenFile) {
    Write-Host ''
    Write-Host 'Akun belum dibuat. Buka alamat di atas dan masukkan token setup ini:' -ForegroundColor Yellow
    Write-Host ("    " + (Get-Content $tokenFile -Raw).Trim()) -ForegroundColor Yellow
}
Write-Host ''
Write-Host "Backup otomatis harian: $DataDir\backups   Log: $DataDir\logs"
