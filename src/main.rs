// Copyright (c) 2026, Finn O'Brien
// SPDX-License-Identifier: BSD-2-Clause

#![no_std]
#![no_main]

extern crate alloc;
mod loader;

use core::fmt::Write;
use loader::NAMES;
use uefi::{
    prelude::*,
    proto::console::text::{Color::*, Key, ScanCode},
};

fn key() -> uefi::Result<Key> {
    system::with_stdin(|input| {
        loop {
            if let Some(key) = input.read_key()? {
                return Ok(key);
            }
            boot::wait_for_event(&[input.wait_for_key_event()?]).map_err(|e| e.status())?;
        }
    })
}

fn clear() {
    system::with_stdout(|out| {
        let _ = out.set_color(LightGray, Black);
        let _ = out.clear();
        let _ = out.enable_cursor(true);
    });
}

fn menu() -> uefi::Result {
    let mut entries = loader::scan();
    let mut selected = entries
        .iter()
        .position(|list| !list.is_empty())
        .unwrap_or(0);
    let mut message = None;
    loop {
        let count = if entries[3].is_empty() { 3 } else { 4 };
        selected = selected.min(count - 1);
        let choices = &entries[selected];
        system::with_stdout(|out| {
            let mode = out.current_mode().ok().flatten();
            let x = mode
                .as_ref()
                .map_or(0, |m| m.columns().saturating_sub(48) / 2);
            let y = mode.as_ref().map_or(0, |m| m.rows().saturating_sub(14) / 2);
            let _ = out.enable_cursor(false);
            let _ = out.set_color(LightGray, Black);
            let _ = out.clear();
            let _ = out.set_cursor_position(x, y);
            let _ = out.set_color(LightCyan, Black);
            let _ = write!(out, r"  /\_/\   PeaksBoot");
            for (i, list) in entries[..count].iter().enumerate() {
                let active = i == selected;
                let _ = out.set_cursor_position(x, y + 3 + i * 2);
                let _ = match (active, list.is_empty()) {
                    (true, _) => out.set_color(Black, Cyan),
                    (_, true) => out.set_color(DarkGray, Black),
                    _ => out.set_color(White, Black),
                };
                let state = if list.is_empty() { "Not found" } else { "" };
                let _ = write!(out, "  {}   {:<27}{:>12}  ", i + 1, NAMES[i], state);
            }
            let _ = out.set_cursor_position(x, y + 10);
            let _ = out.set_color(LightGray, Black);
            if let Some(status) = message {
                let _ = out.set_color(Yellow, Black);
                let _ = write!(out, "  Boot returned: {status:?}");
            } else if let Some(target) = choices.first() {
                let _ = write!(
                    out,
                    "  Vol {}   {:.36}",
                    target.volume,
                    alloc::format!("{}", target.path)
                );
            } else {
                let _ = write!(out, "  No {} EFI loader found", NAMES[selected]);
            }
            let _ = out.set_color(LightCyan, Black);
            let _ = out.set_cursor_position(x, y + 12);
            let _ = write!(out, "  Up/Down   Enter boot   R rescan   Esc exit");
            if choices.len() > 1 {
                let _ = out.set_cursor_position(x, y + 13);
                let _ = write!(out, "  Left/Right   {} loaders", choices.len());
            }
        });

        message = None;
        match key()? {
            Key::Special(ScanCode::ESCAPE) => return Ok(()),
            Key::Special(ScanCode::UP) => selected = (selected + count - 1) % count,
            Key::Special(ScanCode::DOWN) => selected = (selected + 1) % count,
            Key::Special(ScanCode::LEFT) if choices.len() > 1 => entries[selected].rotate_right(1),
            Key::Special(ScanCode::RIGHT) if choices.len() > 1 => entries[selected].rotate_left(1),
            Key::Printable(c) => match char::from(c) {
                '4' if count == 4 => selected = 3,
                'r' | 'R' => entries = loader::scan(),
                '1'..='3' => selected = char::from(c) as usize - '1' as usize,
                '\r' | '\n' => {
                    if let Some(target) = choices.first() {
                        clear();
                        message =
                            Some(target.start().err().map_or(Status::SUCCESS, |e| e.status()));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();
    let _ = boot::set_watchdog_timer(0, 0x10000, None);
    let result = menu();
    clear();
    result.err().map_or(Status::SUCCESS, |e| e.status())
}
