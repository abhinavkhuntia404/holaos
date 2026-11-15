# HOLA OS Deployment & Distribution Guide

This document describes how to deploy, distribute, and execute HOLA OS across virtualized environments, hypervisors, and physical hardware.

---

## 1. Standalone Distribution Package (`dist/`)

The `dist/` directory contains a self-contained release bundle that can be distributed to users or run on any system with QEMU installed—no Rust compiler or build tools required.

### Contents:
- **`holaos-kernel-x86_64.elf`**: The 64-bit Long Mode ELF kernel binary (67.5 KiB).
- **`CHECKSUMS.sha256`**: Cryptographic verification checksum.
- **`run.bat`**: Windows batch launcher (double-click to execute).
- **`run.ps1`**: Windows PowerShell launcher.
- **`run.sh`**: Linux / macOS shell launcher.

### Verifying Integrity:
```bash
sha256sum -c CHECKSUMS.sha256
```
Or in PowerShell:
```powershell
Get-FileHash -Path dist\holaos-kernel-x86_64.elf -Algorithm SHA256
```

---

## 2. Hypervisor & Virtualization Deployment

### 2.1 QEMU (Direct ELF PVH ABI)
Direct kernel boot without disk image overhead:
```bash
qemu-system-x86_64 -kernel holaos-kernel-x86_64.elf -serial stdio -display none
```

To enable the automated exit port:
```bash
qemu-system-x86_64 -kernel holaos-kernel-x86_64.elf -serial stdio -display none -device isa-debug-exit,iobase=0xf4,iosize=0x04
```

### 2.2 Proxmox VE / KVM / libvirt
To run HOLA OS under KVM or libvirt:
1. Transfer `holaos-kernel-x86_64.elf` to the host (e.g., `/var/lib/libvirt/boot/`).
2. Configure the VM domain XML:
```xml
<os>
  <type arch="x86_64" machine="q35">hvm</type>
  <kernel>/var/lib/libvirt/boot/holaos-kernel-x86_64.elf</kernel>
  <boot dev="hd"/>
</os>
```
3. Connect a virtual serial console:
```xml
<serial type="pty">
  <target type="isa-serial" port="0"/>
</serial>
<console type="pty">
  <target type="serial" port="0"/>
</console>
```

---

## 3. Network Booting (PXE / iPXE)

HOLA OS supports direct multiboot/PVH network booting over TFTP/HTTP via iPXE:

```text
#!ipxe
dhcp
kernel http://192.168.1.100/holaos-kernel-x86_64.elf
boot
```

---

## 4. Bare-Metal Physical Hardware Deployment (USB / GRUB2)

To boot HOLA OS on physical x86_64 hardware:

1. Format a USB drive with FAT32 and install GRUB2 or Limine:
   ```bash
   grub-install --target=x86_64-efi --efi-directory=/mnt/usb --boot-directory=/mnt/usb/boot --removable
   ```
2. Copy `holaos-kernel-x86_64.elf` to `/mnt/usb/boot/holaos.elf`.
3. Configure `/mnt/usb/boot/grub/grub.cfg`:
   ```text
   set timeout=5
   set default=0

   menuentry "HOLA OS (x86_64 Long Mode)" {
       multiboot2 /boot/holaos.elf
       boot
   }
   ```
4. Insert the USB drive into target hardware, ensure serial COM1 or video output is configured, and select the USB drive from the UEFI/BIOS boot menu.

