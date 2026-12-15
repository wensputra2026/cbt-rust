<#
.SYNOPSIS
    Mendaftarkan CBT Rust (`cbt_server.exe`) agar otomatis berjalan saat Windows menyala
    dan otomatis restart apabila berhenti (menggunakan Windows Scheduled Task tanpa dependensi pihak ketiga).
.NOTES
    Jalankan sebagai Administrator untuk mendaftarkan task startup sistem:
      powershell -ExecutionPolicy Bypass -File C:\laragon\www\cbt-rust\deploy\install-windows-service.ps1
#>

param(
    [string]$AppDir = "C:\laragon\www\cbt-rust",
    [string]$TaskName = "CBTRustServer",
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"

if ($Uninstall) {
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue
    Write-Host "Scheduled Task '$TaskName' berhasil dihapus." -ForegroundColor Yellow
    exit 0
}

$exe = Join-Path $AppDir "target\release\cbt_server.exe"
if (-not (Test-Path $exe)) {
    throw "Binary release belum dibangun: $exe. Jalankan 'cargo build --release -p cbt_server' terlebih dahulu."
}

$logDir = Join-Path $AppDir "logs"
if (-not (Test-Path $logDir)) {
    New-Item -ItemType Directory -Path $logDir | Out-Null
}

$action = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $AppDir
$triggerBoot = New-ScheduledTaskTrigger -AtStartup
$settings = New-ScheduledTaskSettingsSet `
    -AllowStartIfOnBatteries `
    -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -RestartCount 999 `
    -RestartInterval (New-TimeSpan -Minutes 1) `
    -MultipleInstances IgnoreNew

Register-ScheduledTask `
    -TaskName $TaskName `
    -Action $action `
    -Trigger $triggerBoot `
    -Settings $settings `
    -Description "Server CBT Rust (Axum + Leptos WASM) pada http://127.0.0.1:8090" `
    -Force | Out-Null

Write-Host "Berhasil mendaftarkan Windows Startup Task '$TaskName' -> $exe" -ForegroundColor Green
Write-Host "Untuk memulai sekarang: Start-ScheduledTask -TaskName $TaskName"
Write-Host "Untuk melepas: .\install-windows-service.ps1 -Uninstall"
