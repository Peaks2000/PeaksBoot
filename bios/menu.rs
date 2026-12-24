// Copyright (c) 2026, Finn O'Brien
// SPDX-License-Identifier: BSD-2-Clause

#![no_std]
#![no_main]

// All firmware calls are synchronous. read_sector uses fixed buffers
// for the MBR and partition sector. No buffer reference escapes inspection.
unsafe extern "C" {
    fn text_mode();
    fn write_at(position: u32, color: u32, text: *const u8, len: usize);
    fn read_key() -> u32;
    fn read_sector(drive: u32, lba: u32) -> u32;
    fn chainload(drive: u32) -> !;
}

fn syslinux(drive: u8, partition: &[u8; 16]) -> bool {
    if partition[0] != 0x80 || !matches!(partition[4], 0x0b | 0x0c | 0x0e | 0xef) {
        return false;
    }
    let lba = u32::from_le_bytes([partition[8], partition[9], partition[10], partition[11]]);
    if lba == 0 || unsafe { read_sector(drive.into(), lba) } == 0 {
        return false;
    }
    let boot = unsafe { &*(0x9000 as *const [u8; 512]) };
    boot[3..11] == *b"SYSLINUX" && boot[510..] == [0x55, 0xaa]
}

fn inspect(drive: u8) -> Option<&'static [u8]> {
    if !(0..3).any(|_| unsafe { read_sector(drive.into(), 0) != 0 }) {
        return None;
    }
    let sector = unsafe { &*(0x7c00 as *const [u8; 512]) };
    if sector[510..] != [0x55, 0xaa]
        || sector[428..440] == *b"PeaksBootMBR"
        || sector[..440].iter().all(|&b| b == 0)
    {
        return None;
    }
    // Hints for display only. Always load the selected disk's own MBR.
    let has = |tag: &[u8]| sector[..440].windows(tag.len()).any(|s| s == tag);
    let kind = |id| (0..4).any(|i| sector[450 + i * 16] == id);
    Some(if kind(0xaf) {
        b"Darwin"
    } else if kind(0xa5) {
        b"FreeBSD"
    } else if kind(0x83)
        || has(b"SYSLINUX")
        || sector[446..510]
            .as_chunks::<16>()
            .0
            .iter()
            .any(|p| syslinux(drive, p))
    {
        b"Linux"
    } else if has(b"GRUB") {
        b"GRUB"
    } else {
        b"BIOS disk"
    })
}

fn line(row: u32, color: u32, text: &[u8]) {
    unsafe { write_at(row * 256 + 18, color, text.as_ptr(), text.len()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn menu(own: u32, disks: u32) -> ! {
    let mut drives: [(u8, &[u8]); 9] = [(0, b""); 9];
    let mut selected = 0;
    'scan: loop {
        unsafe { text_mode() };
        line(4, 0x0b, br"  /\_/\   PeaksBoot                    BIOS");
        let mut count = 0;
        for drive in 0x80..0x80 + disks.min(16) as u8 {
            if u32::from(drive) == own {
                continue;
            }
            if let Some(name) = inspect(drive) {
                let Some(slot) = drives.get_mut(count) else {
                    break;
                };
                *slot = (drive, name);
                count += 1;
                if count == drives.len() {
                    break;
                }
            }
        }
        if count == 0 {
            line(8, 7, b"  No other bootable BIOS disks found");
            line(10, 0x0b, b"  R rescan");
            while !matches!(unsafe { read_key() } as u8, b'r' | b'R') {}
            continue;
        }
        selected = selected.min(count - 1);
        line(19, 0x0b, b"  Up/Down   Enter boot   R rescan");
        loop {
            for (i, &(drive, name)) in drives.iter().take(count).enumerate() {
                let mut label = [b' '; 45];
                label[2] = b'1' + i as u8;
                for (dst, src) in label[6..39].iter_mut().zip(name) {
                    *dst = *src;
                }
                label[39..43].copy_from_slice(b"0x80");
                label[42] = b"0123456789ABCDEF"[usize::from(drive & 15)];
                line(
                    7 + i as u32,
                    if i == selected { 0x30 } else { 0x0f },
                    &label,
                );
            }
            let key = unsafe { read_key() };
            match key as u8 {
                b'r' | b'R' => continue 'scan,
                b'1'..=b'9' if (key as u8 - b'1') < count as u8 => {
                    selected = (key as u8 - b'1') as usize
                }
                b'\r' => {
                    let Some(&(drive, _)) = drives.get(selected) else {
                        continue 'scan;
                    };
                    if inspect(drive).is_some() {
                        unsafe { chainload(drive.into()) }
                    }
                    line(17, 0x0e, b"  Disk unavailable. Press R to rescan.");
                }
                _ if key >> 8 == 0x48 => selected = (selected + count - 1) % count,
                _ if key >> 8 == 0x50 => selected = (selected + 1) % count,
                _ => {}
            }
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}
