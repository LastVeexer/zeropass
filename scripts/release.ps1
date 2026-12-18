<#
.SYNOPSIS
    Membuat rilis ZeroPass bertanda tangan (dijalankan HANYA di laptop pemilik).

.DESCRIPTION
    Sekali saja, buat kunci tanda tangan rilis:

        powershell -ExecutionPolicy Bypass -File .\scripts\release.ps1 -Keygen

    Ini membuat kunci privat terenkripsi passphrase di %USERPROFILE%\.zeropass-release\
    (CADANGKAN OFFLINE) dan menulis kunci publik ke crates\zp-release\release.pub,
    lalu meng-commit file publik itu.

    Setiap rilis:

        powershell -ExecutionPolicy Bypass -File .\scripts\release.ps1 -Version 0.2.0

    Langkahnya: cek repo bersih -> set versi di Cargo.toml -> build.ps1 (semua test)
    -> catatan rilis (Notepad) -> zp-release package (zip + manifest + tanda tangan
    Ed25519 + ML-DSA-65) -> commit + tag vX.Y.Z -> push -> GitHub Release (lewat
    GitHub CLI "gh" bila terpasang; jika tidak, petunjuk upload manual ditampilkan).

    Lihat docs/UPDATE.md.
#>
[CmdletBinding(DefaultParameterSetName = 'Release')]
param(
    [Parameter(ParameterSetName = 'Keygen', Mandatory = $true)]
    [switch]$Keygen,
    [Parameter(ParameterSetName = 'Release', Mandatory = $true)]
    [string]$Version,
    # Versi terendah yang boleh langsung update ke rilis ini.
    [Parameter(ParameterSetName = 'Release')]
    [string]$MinVersion = '0.1.0',
    # File catatan rilis. Kosong = Notepad dibuka.
    [Parameter(ParameterSetName = 'Release')]
    [string]$NotesFile = '',
    # Jangan push dan jangan buat GitHub Release (uji lokal).
    [Parameter(ParameterSetName = 'Release')]
    [switch]$NoPublish
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
$ScriptDir = $PSScriptRoot
if (-not $ScriptDir) { $ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path }
$Root = Split-Path -Parent $ScriptDir
Set-Location $Root

function Step($msg) { Write-Host "`n==> $msg" -ForegroundColor Cyan }
function Fail($msg) { Write-Host "`nGAGAL: $msg" -ForegroundColor Red; exit 1 }
function Native([string]$what, [scriptblock]$cmd) {
    & $cmd
    if ($LASTEXITCODE -ne 0) { Fail $what }
}

$PubFile = Join-Path $Root 'crates\zp-release\release.pub'
$KeyDir  = Join-Path $env:USERPROFILE '.zeropass-release'
$Tool    = Join-Path $Root 'target\release\zp-release.exe'

Step 'Membangun alat zp-release'
Native 'cargo build zp-release' { cargo build --release -p zp-release --features tool --bin zp-release }

# ---------------------------------------------------------------------------
if ($Keygen) {
    if (Test-Path (Join-Path $KeyDir 'release.zpkey')) { Fail "Kunci sudah ada di $KeyDir. Jangan dibuat ulang." }
    Step 'Membuat kunci rilis (Ed25519 + ML-DSA-65)'
    Native 'keygen' { & $Tool keygen --dir $KeyDir }
    Copy-Item (Join-Path $KeyDir 'release.pub') $PubFile -Force
    Native 'git add' { git add -- $PubFile }
    Native 'git commit' { git commit -m 'Kunci publik rilis (release.pub)' }
    Write-Host ''
    Write-Host 'Selesai. Langkah berikutnya:' -ForegroundColor Green
    Write-Host "  1. CADANGKAN folder $KeyDir ke flashdisk/tempat offline (kunci privat + passphrase)."
    Write-Host '  2. git push'
    exit 0
}

# ---------------------------------------------------------------------------
Step 'Pemeriksaan awal'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { Fail "Versi harus X.Y.Z, bukan '$Version'" }
if (-not (Get-Content $PubFile -Raw -ErrorAction SilentlyContinue)) { Fail 'release.pub kosong. Jalankan dulu: release.ps1 -Keygen' }
if (-not (Test-Path (Join-Path $KeyDir 'release.zpkey'))) { Fail "Kunci privat tidak ada di $KeyDir" }
$branch = (git rev-parse --abbrev-ref HEAD).Trim()
if ($branch -ne 'main') { Fail "Rilis hanya dari branch main (sekarang: $branch)" }
if (git status --porcelain) { Fail 'Ada perubahan yang belum di-commit. Commit atau buang dulu.' }
if (git tag --list "v$Version") { Fail "Tag v$Version sudah ada." }

Step "Versi $Version di Cargo.toml"
$cargo = Join-Path $Root 'Cargo.toml'
$text = [IO.File]::ReadAllText($cargo)
$re = '(?m)^(\[workspace\.package\][^\[]*?^version\s*=\s*")([^"]+)(")'
$m = [regex]::Match($text, $re)
if (-not $m.Success) { Fail 'Tidak menemukan version di [workspace.package]' }
$old = $m.Groups[2].Value
if ($old -ne $Version) {
    $text = [regex]::Replace($text, $re, ('${1}' + $Version + '${3}'))
    [IO.File]::WriteAllText($cargo, $text, (New-Object Text.UTF8Encoding $false))
    Write-Host "    $old -> $Version"
}

Step 'Build + semua test (build.ps1)'
& powershell -ExecutionPolicy Bypass -File (Join-Path $ScriptDir 'build.ps1') -FromRelease
if ($LASTEXITCODE -ne 0) {
    cmd /c "git checkout -- Cargo.toml Cargo.lock >nul 2>&1"
    Fail 'build.ps1 gagal; versi dikembalikan.'
}
$exe = Join-Path $Root 'target\release\zeropass.exe'
$built = ((& $exe --version) -replace '^zeropass\s+', '').Trim()
if ($built -ne $Version) { Fail "zeropass.exe melaporkan versi $built, bukan $Version" }

Step 'Catatan rilis'
$notes = $NotesFile
if (-not $notes) {
    $notes = Join-Path $env:TEMP "zeropass-notes-$Version.txt"
    if (-not (Test-Path $notes)) {
        [IO.File]::WriteAllText($notes, "Tulis perubahan di versi $Version di sini (baris pertama = ringkasan).`r`n")
    }
    Write-Host '    Notepad dibuka. Simpan lalu tutup untuk melanjutkan.'
    Start-Process notepad.exe -ArgumentList "`"$notes`"" -Wait
}
if (-not (Get-Content $notes -Raw).Trim()) { Fail 'Catatan rilis kosong.' }

Step 'Membuat paket rilis bertanda tangan'
$out = Join-Path $Root "dist\release-$Version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
Native 'zp-release package' {
    & $Tool package --version $Version --min-version $MinVersion --exe $exe `
        --updater (Join-Path $Root 'target\release\zeropass-updater.exe') --notes $notes --out $out --dir $KeyDir
}

Step "Commit + tag v$Version"
git add -- Cargo.toml Cargo.lock
if (git diff --cached --name-only) { Native 'git commit' { git commit -m "Rilis v$Version" } }
Native 'git tag' { git tag -a "v$Version" -m "ZeroPass $Version" }

if ($NoPublish) {
    Write-Host "`nPaket ada di $out (tidak dipublikasikan karena -NoPublish)." -ForegroundColor Green
    exit 0
}

Step 'Push ke GitHub'
Native 'git push' { git push origin main }
Native 'git push tag' { git push origin "v$Version" }

$files = Get-ChildItem $out -File | ForEach-Object { $_.FullName }
if (Get-Command gh -ErrorAction SilentlyContinue) {
    Step 'GitHub Release (gh)'
    Native 'gh release create' { gh release create "v$Version" @files --title "ZeroPass $Version" --notes-file $notes --verify-tag }
    Write-Host "`nRilis v$Version dipublikasikan. Optiplex akan melihatnya dalam 6 jam, atau klik 'Cek sekarang'." -ForegroundColor Green
} else {
    $remote = (git remote get-url origin).Trim() -replace '\.git$', '' -replace '^git@github\.com:', 'https://github.com/'
    Write-Host ''
    Write-Host 'GitHub CLI (gh) tidak terpasang. Buat rilis manual:' -ForegroundColor Yellow
    Write-Host "  1. Buka $remote/releases/new?tag=v$Version"
    Write-Host "  2. Judul: ZeroPass $Version ; isi catatan dari $notes"
    Write-Host "  3. Unggah SEMUA file di $out :"
    $files | ForEach-Object { Write-Host "       $_" }
    Write-Host '  4. Publish release (jangan centang pre-release).'
    Write-Host '  (Atau pasang gh: winget install GitHub.cli, lalu gh auth login)'
    Start-Process "$remote/releases/new?tag=v$Version"
}
