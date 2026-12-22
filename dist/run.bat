@echo off
setlocal
set "SCRIPT_DIR=%~dp0"
set "QEMU=C:\Users\victus\qemu\qemu-system-x86_64.exe"
if not exist "%QEMU%" set "QEMU=qemu-system-x86_64"

set "DISK_ARGS="
if exist "%SCRIPT_DIR%hola_disk.img" (
    set "DISK_ARGS=-drive file="%SCRIPT_DIR%hola_disk.img",format=raw,if=virtio"
)

echo Starting HOLA OS in QEMU (1024x768x32bpp, Storage Engine 1.0, Native Networking)...
"%QEMU%" -kernel "%SCRIPT_DIR%holaos-kernel-x86_64.elf" -netdev user,id=net0 -device virtio-net-pci,netdev=net0 -serial stdio %DISK_ARGS%
