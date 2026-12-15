<#
.SYNOPSIS
    Backup penuh non-destruktif pra-cutover / rutin untuk Database MySQL `cbt`, folder `uploads/`,
    konfigurasi `.env`, pencatatan jumlah baris seluruh 71 tabel, dan verifikasi SHA-256.
.NOTES
    Tidak pernah mengubah database `cbt` atau folder sumber `C:\laragon\www\cbt`.
#>

param(
    [string]$BackupRoot = "C:\laragon\www\cbt-rust\backups",
    [string]$MysqlBinDir = "C:\laragon\bin\mysql\mysql-8.0.30-winx64\bin",
    [string]$DbHost = "127.0.0.1",
    [int]$DbPort = 3306,
    [string]$DbUser = "root",
    [string]$DbName = "cbt",
    [string]$RustDir = "C:\laragon\www\cbt-rust",
    [string]$LegacyUploadsDir = "C:\laragon\www\cbt\uploads"
)

$ErrorActionPreference = "Stop"
$stamp = Get-Date -Format "yyyyMMdd_HHmmss"
$outDir = Join-Path $BackupRoot "backup_$stamp"
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

$mysqldump = Join-Path $MysqlBinDir "mysqldump.exe"
$mysql = Join-Path $MysqlBinDir "mysql.exe"
$sqlFile = Join-Path $outDir "${DbName}_${stamp}.sql"

Write-Host "[1/4] Membuat dump non-destruktif MySQL '$DbName' -> $sqlFile ..."
& $mysqldump --host=$DbHost --port=$DbPort --user=$DbUser --single-transaction --routines --triggers --default-character-set=utf8mb4 $DbName --result-file=$sqlFile
if ($LASTEXITCODE -ne 0) { throw "mysqldump gagal dengan kode $LASTEXITCODE" }

Write-Host "[2/4] Mencatat jumlah baris seluruh tabel database '$DbName' ..."
$countFile = Join-Path $outDir "table_row_counts.txt"
$query = "SELECT table_name, table_rows FROM information_schema.tables WHERE table_schema='$DbName' ORDER BY table_name;"
& $mysql --host=$DbHost --port=$DbPort --user=$DbUser -N -e $query | Out-File -FilePath $countFile -Encoding utf8

Write-Host "[3/4] Mengarsipkan konfigurasi dan folder uploads ..."
$envPath = Join-Path $RustDir ".env"
if (Test-Path $envPath) {
    Copy-Item $envPath (Join-Path $outDir "cbt-rust.env.bak")
}
$rustUploads = Join-Path $RustDir "uploads"
if (Test-Path $rustUploads) {
    Compress-Archive -Path "$rustUploads\*" -DestinationPath (Join-Path $outDir "rust_uploads_${stamp}.zip") -Force
}
if (Test-Path $LegacyUploadsDir) {
    Compress-Archive -Path "$LegacyUploadsDir\*" -DestinationPath (Join-Path $outDir "legacy_uploads_${stamp}.zip") -Force
}

Write-Host "[4/4] Menghitung SHA-256 checksum & verifikasi isi SQL ..."
$manifest = Join-Path $outDir "SHA256SUMS.txt"
Get-ChildItem $outDir -File | Where-Object { $_.Name -ne "SHA256SUMS.txt" } | ForEach-Object {
    $h = Get-FileHash $_.FullName -Algorithm SHA256
    "$($h.Hash)  $($_.Name)  ($($_.Length) bytes)"
} | Out-File -FilePath $manifest -Encoding utf8

$hasCreate = Select-String -Path $sqlFile -Pattern "CREATE TABLE" -Quiet
if (-not $hasCreate) { throw "Verifikasi gagal: berkas SQL tidak memuat CREATE TABLE!" }

Write-Host "BACKUP & VERIFIKASI SUKSES: $outDir" -ForegroundColor Green
Get-Content $manifest
