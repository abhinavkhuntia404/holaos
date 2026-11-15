# HOLA OS Release Packaging & Deployment Script
# Creates a self-contained, portable distribution in dist/

$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path "$PSScriptRoot\.."
Set-Location $RootDir

Write-Host "=======================================================" -ForegroundColor Cyan
Write-Host "         HOLA OS Distribution Packaging                " -ForegroundColor Cyan
Write-Host "=======================================================" -ForegroundColor Cyan

# 1. Ensure fresh release build
Write-Host "[1/4] Ensuring clean release build..." -ForegroundColor Yellow
& powershell -ExecutionPolicy Bypass -File "$RootDir\scripts\build.ps1" -Release

$KernelSrc = "$RootDir\target\x86_64-unknown-none\release\kernel"
if (-not (Test-Path $KernelSrc)) {
    Write-Error "Release kernel binary was not found at $KernelSrc"
}

# 2. Create dist directory
$DistDir = "$RootDir\dist"
if (Test-Path $DistDir) {
    Remove-Item -Recurse -Force $DistDir
}
New-Item -ItemType Directory -Path $DistDir | Out-Null

# 3. Copy binary
Write-Host "[2/4] Staging release kernel..." -ForegroundColor Yellow
$KernelDest = "$DistDir\holaos-kernel-x86_64.elf"
Copy-Item -Path $KernelSrc -Destination $KernelDest

# 4. Generate SHA-256 Checksum
Write-Host "[3/4] Generating checksums..." -ForegroundColor Yellow
$Hash = (Get-FileHash -Path $KernelDest -Algorithm SHA256).Hash
"$Hash  holaos-kernel-x86_64.elf" | Out-File -FilePath "$DistDir\CHECKSUMS.sha256" -Encoding ascii

# 5. Generate portable launch scripts
Write-Host "[4/4] Generating portable launch scripts..." -ForegroundColor Yellow

# Windows Batch Launcher
@'
@echo off
setlocal
echo =======================================================
echo          Launching HOLA OS in QEMU (x86_64)
echo =======================================================
set QEMU=C:\Users\victus\qemu\qemu-system-x86_64.exe
if not exist "%QEMU%" set QEMU=qemu-system-x86_64
"%QEMU%" -kernel "%~dp0holaos-kernel-x86_64.elf" -serial stdio -display none
pause
'@ | Out-File -FilePath "$DistDir\run.bat" -Encoding ascii

# Windows PowerShell Launcher
@'
# HOLA OS Standalone Launcher (PowerShell)
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
if (-not (Test-Path $Qemu)) { $Qemu = "qemu-system-x86_64" }
$Kernel = Join-Path $PSScriptRoot "holaos-kernel-x86_64.elf"
Write-Host "Starting HOLA OS in QEMU..." -ForegroundColor Cyan
& $Qemu -kernel $Kernel -serial stdio -display none
'@ | Out-File -FilePath "$DistDir\run.ps1" -Encoding ascii

# Linux / macOS Shell Launcher
@'
#!/bin/sh
set -e
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
QEMU="${QEMU:-qemu-system-x86_64}"
echo "Starting HOLA OS in QEMU..."
exec "$QEMU" -kernel "$SCRIPT_DIR/holaos-kernel-x86_64.elf" -serial stdio -display none
'@ | Out-File -FilePath "$DistDir\run.sh" -Encoding ascii

Write-Host "`n=======================================================" -ForegroundColor Green
Write-Host " DEPLOYMENT PACKAGE GENERATED" -ForegroundColor Green
Write-Host " Output Directory: $DistDir" -ForegroundColor Green
Write-Host " Binary:           holaos-kernel-x86_64.elf" -ForegroundColor Green
Write-Host " SHA-256:          $Hash" -ForegroundColor Green
Write-Host "=======================================================" -ForegroundColor Green

