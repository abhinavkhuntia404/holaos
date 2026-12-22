#!/bin/sh
set -e
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
QEMU="${QEMU:-qemu-system-x86_64}"
DISK_ARGS=""
if [ -f "$SCRIPT_DIR/hola_disk.img" ]; then
    DISK_ARGS="-drive file=$SCRIPT_DIR/hola_disk.img,format=raw,if=virtio"
fi
echo "Starting HOLA OS in QEMU..."
exec "$QEMU" -kernel "$SCRIPT_DIR/holaos-kernel-x86_64.elf" -netdev user,id=net0 -device virtio-net-pci,netdev=net0 -serial stdio $DISK_ARGS
