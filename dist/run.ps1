# HOLA OS Standalone Launcher (PowerShell)
$Qemu = "C:\Users\victus\qemu\qemu-system-x86_64.exe"
if (-not (Test-Path $Qemu)) { $Qemu = "qemu-system-x86_64" }
$Kernel = Join-Path $PSScriptRoot "holaos-kernel-x86_64.elf"
$Disk = Join-Path $PSScriptRoot "hola_disk.img"
$QemuArgs = @(
    "-kernel", $Kernel,
    "-netdev", "user,id=net0",
    "-device", "virtio-net-pci,netdev=net0",
    "-serial", "stdio"
)
if (Test-Path $Disk) {
    $QemuArgs += @("-drive", "file=$Disk,format=raw,if=virtio")
}
Write-Host "Starting HOLA OS in QEMU (1024x768x32bpp, Storage Engine 1.0, Native Networking)..." -ForegroundColor Cyan
& $Qemu @QemuArgs
