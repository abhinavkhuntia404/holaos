# HOLA OS Bootable ISO Builder (GRUB2 / xorriso)
# Requires grub-mkrescue and xorriso (e.g. via WSL, MSYS2, or Linux).
$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path "$PSScriptRoot\.."
$IsoRoot = Join-Path $RootDir "target\iso_root"
$BootGrub = Join-Path $IsoRoot "boot\grub"
$Kernel = Join-Path $RootDir "dist\holaos-kernel-x86_64.elf"
$OutIso = Join-Path $RootDir "dist\holaos-5.0.0-x86_64.iso"

if (-not (Test-Path $Kernel)) {
    Write-Error "Kernel not found at $Kernel. Run scripts\package_dist.ps1 first."
}

New-Item -ItemType Directory -Force -Path $BootGrub | Out-Null
Copy-Item $Kernel (Join-Path $IsoRoot "boot\holaos-kernel-x86_64.elf") -Force

@"
set timeout=3
set default=0

menuentry "HOLA OS 5.0.0 (x86-64)" {
    multiboot2 /boot/holaos-kernel-x86_64.elf
    boot
}
"@ | Out-File (Join-Path $BootGrub "grub.cfg") -Encoding ascii

$grubRescue = Get-Command grub-mkrescue -ErrorAction SilentlyContinue
if ($grubRescue) {
    & grub-mkrescue -o $OutIso $IsoRoot
    Write-Host "Bootable ISO created at $OutIso" -ForegroundColor Green
} else {
    Write-Host "ISO staging directory prepared at $IsoRoot" -ForegroundColor Yellow
    Write-Host "Install grub-mkrescue + xorriso (e.g., via WSL Ubuntu) and run: grub-mkrescue -o dist/holaos-5.0.0-x86_64.iso target/iso_root" -ForegroundColor Cyan
}
