#!/bin/sh
# Copyright (c) 2026, Finn O'Brien
# SPDX-License-Identifier: BSD-2-Clause

# Linux host: rustup target add i586-unknown-linux-gnu x86_64-unknown-uefi
# Requires GNU binutils, util-linux, dosfstools and mtools. No root or mounts.
set -eu
cd "$(dirname "$0")"
cargo build --release --locked --target x86_64-unknown-uefi --target-dir target
efi=target/x86_64-unknown-uefi/release/peaksboot.efi
tmp=$(mktemp -d target/.image.XXXXXX)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM

as --32 bios/mbr.S -o "$tmp/mbr.o"
ld -m elf_i386 -Ttext 0x7c00 "$tmp/mbr.o" -o "$tmp/mbr.elf"
objcopy -j .text -O binary "$tmp/mbr.elf" "$tmp/mbr"
test "$(wc -c < "$tmp/mbr")" -eq 440

# Use i586 (no SSE) with 32-bit registers in a real-mode code segment.
rustc --target i586-unknown-linux-gnu --edition 2024 -C opt-level=s \
    -C relocation-model=static -C panic=abort -C jump-tables=no \
    --emit asm bios/menu.rs -o "$tmp/menu.s"
{ echo .code16gcc; cat "$tmp/menu.s"; } | as --32 -o "$tmp/menu.o"
as --32 bios/entry.S -o "$tmp/entry.o"
ld -m elf_i386 -T bios/menu.ld "$tmp/entry.o" "$tmp/menu.o" -o "$tmp/menu"
test "$(wc -c < "$tmp/menu")" -le 6144

# An active FAT32 ESP on an MBR disk works as removable media for both paths.
truncate -s 65M "$tmp/disk"
sfdisk --quiet "$tmp/disk" <<'PART'
label: dos
start=2048, size=131072, type=ef, bootable
PART
dd if="$tmp/mbr" of="$tmp/disk" conv=notrunc status=none
dd if="$tmp/menu" of="$tmp/disk" seek=1 conv=notrunc status=none
truncate -s 64M "$tmp/esp"
mkfs.fat -F 32 -h 2048 -n PEAKSBOOT "$tmp/esp"
mmd -i "$tmp/esp" ::EFI ::EFI/BOOT
mcopy -i "$tmp/esp" LICENSE ::LICENSE
mcopy -i "$tmp/esp" "$efi" ::EFI/BOOT/BOOTX64.EFI
fsck.fat -n "$tmp/esp"
dd if="$tmp/esp" of="$tmp/disk" bs=1M seek=1 conv=notrunc,sparse status=none
sfdisk --verify "$tmp/disk"
mcopy -i "$tmp/disk@@1M" ::EFI/BOOT/BOOTX64.EFI "$tmp/check.efi"
cmp "$tmp/check.efi" "$efi"
mcopy -i "$tmp/disk@@1M" ::LICENSE "$tmp/check.license"
cmp "$tmp/check.license" LICENSE
mv -T "$tmp/disk" target/PeaksBoot.img
echo "Built target/PeaksBoot.img"
