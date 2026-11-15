# HOLA OS QEMU Launcher Script (PowerShell)
# Architecture: x86_64
# Supported Modes:
#   -Mode test        (Automated CI verification via isa-debug-exit)
#   -Mode interactive (Serial console interactive session)

param (
    [ValidateSet("test", "interactive")]
    [string]$Mode = "test",

    [ValidateSet("debug", "release")]
    [string]$Profile = "release"
)

$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path "$PSScriptRoot\.."
Set-Location $RootDir

$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
if (-not (Test-Path $Qemu)) {
    $Qemu = (Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue).Source
}
if (-not $Qemu) {
    Write-Error "QEMU executable (qemu-system-x86_64) was not found."
}

$KernelBin = "target/x86_64-unknown-none/$Profile/kernel"
if (-not (Test-Path $KernelBin)) {
    Write-Error "Kernel binary not found at $KernelBin. Please run build.ps1 first."
}

Write-Host "=======================================================" -ForegroundColor Cyan
Write-Host "            HOLA OS QEMU Launcher                      " -ForegroundColor Cyan
Write-Host " Kernel Binary : $KernelBin" -ForegroundColor Cyan
Write-Host " Execution Mode: $Mode" -ForegroundColor Cyan
Write-Host "=======================================================" -ForegroundColor Cyan

if ($Mode -eq "test") {
    # Headless automated execution with debug exit port 0xf4
    Write-Host "[LAUNCH] Executing automated verification in QEMU..." -ForegroundColor Yellow
    & $Qemu -kernel $KernelBin -serial stdio -display none -device isa-debug-exit,iobase=0xf4,iosize=0x04
} else {
    # Interactive mode with graphical VGA window & stdio serial console
    Write-Host "[LAUNCH] Launching interactive kernel session..." -ForegroundColor Yellow
    Write-Host "[HINT] A graphical QEMU display window will open showing the HOLA OS VGA Dashboard." -ForegroundColor Green
    Write-Host "[HINT] Type commands directly into this terminal window (COM1 serial shell)." -ForegroundColor Green
    & $Qemu -kernel $KernelBin -serial stdio
}

