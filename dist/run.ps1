# HOLA OS Standalone Launcher (PowerShell)
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
if (-not (Test-Path $Qemu)) { $Qemu = "qemu-system-x86_64" }
$Kernel = Join-Path $PSScriptRoot "holaos-kernel-x86_64.elf"
Write-Host "Starting HOLA OS in QEMU..." -ForegroundColor Cyan
& $Qemu -kernel $Kernel -serial stdio -display none
