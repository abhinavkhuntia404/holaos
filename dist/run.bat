@echo off
setlocal
echo =======================================================
echo     Launching HOLA OS Graphical Desktop in QEMU
echo =======================================================
set QEMU=C:\Users\victus\qemu\qemu-system-x86_64.exe
if not exist "%QEMU%" set QEMU=qemu-system-x86_64
"%QEMU%" -kernel "%~dp0holaos-kernel-x86_64.elf" -serial stdio
pause
