#!/bin/sh
set -e
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
QEMU="${QEMU:-qemu-system-x86_64}"
echo "Starting HOLA OS in QEMU..."
exec "$QEMU" -kernel "$SCRIPT_DIR/holaos-kernel-x86_64.elf" -serial stdio -display none
