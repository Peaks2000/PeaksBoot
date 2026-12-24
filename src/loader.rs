use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use uefi::{
    CString16,
    boot::LoadImageSource,
    prelude::*,
    proto::{
        BootPolicy,
        device_path::{
            DevicePathNodeEnum,
            build::{DevicePathBuilder, media::FilePath},
        },
        loaded_image::LoadedImage,
        media::{
            file::{Directory, File, FileAttribute, FileHandle, FileMode},
            fs::SimpleFileSystem,
        },
    },
};

pub const NAMES: [&str; 3] = ["Darwin", "FreeBSD", "Linux"];
const PATHS: [&[&str]; 3] = [
    &[
        r"\EFI\Darwin\boot.efi",
        r"\EFI\PureDarwin\boot.efi",
        r"\System\Library\CoreServices\boot.efi",
        r"\EFI\OC\OpenCore.efi",
    ],
    &[r"\EFI\FreeBSD\loader.efi", r"\boot\loader.efi"],
    &[
        r"\EFI\systemd\systemd-bootx64.efi",
        r"\EFI\ubuntu\shimx64.efi",
        r"\EFI\fedora\shimx64.efi",
        r"\EFI\debian\shimx64.efi",
        r"\EFI\GRUB\grubx64.efi",
        r"\EFI\ubuntu\grubx64.efi",
        r"\EFI\fedora\grubx64.efi",
        r"\EFI\debian\grubx64.efi",
    ],
];
const FALLBACK: &str = r"\EFI\BOOT\BOOTX64.EFI";

pub struct Target {
    pub volume: usize,
    pub path: CString16,
    device: Handle,
}

fn open(root: &mut Directory, path: &str) -> Option<FileHandle> {
    root.open(
        &CString16::try_from(path).ok()?,
        FileMode::Read,
        FileAttribute::empty(),
    )
    .ok()
}

// Removable media share a filename. These hints only label the menu;
// firmware still loads and authenticates the selected executable.
fn removable(root: &mut Directory) -> Option<usize> {
    let mut file = open(root, FALLBACK)?.into_regular_file()?;
    if open(root, r"\EFI\BOOT\kernel").is_some() && open(root, r"\EFI\BOOT\bootargs.txt").is_some()
    {
        return Some(0);
    }
    let mut bytes = vec![0; 1024 * 1024];
    let n = file.read(&mut bytes).ok()?;
    let signature = b"FreeBSD/amd64 EFI loader, Revision ";
    bytes[..n]
        .windows(signature.len() + 1)
        .any(|s| s.starts_with(signature) && s[signature.len()].is_ascii_digit())
        .then_some(1)
}

// A copy installed as a boot option may share an ESP with a removable loader.
fn current_image() -> Option<(Handle, String)> {
    let image = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle()).ok()?;
    let device = image.device()?;
    let mut path = String::new();
    for node in image.file_path()?.node_iter() {
        if let Ok(DevicePathNodeEnum::MediaFilePath(file)) = node.as_enum() {
            path.push_str(&file.path_name().to_cstring16().ok()?.to_string());
        }
    }
    Some((device, path))
}

pub fn scan() -> [Vec<Target>; 3] {
    let mut entries = [Vec::new(), Vec::new(), Vec::new()];
    let own = current_image();
    let mut devices = boot::find_handles::<SimpleFileSystem>().unwrap_or_default();
    devices.sort_by_key(|&device| own.as_ref().is_none_or(|(d, _)| *d != device));

    for (index, device) in devices.into_iter().enumerate() {
        let Ok(mut fs) = boot::open_protocol_exclusive::<SimpleFileSystem>(device) else {
            continue;
        };
        let Ok(mut root) = fs.open_volume() else {
            continue;
        };
        let mut add = |os: usize, path: &str| {
            if own.as_ref().is_some_and(|(d, name)| {
                *d == device
                    && name
                        .trim_start_matches('\\')
                        .eq_ignore_ascii_case(path.trim_start_matches('\\'))
            }) {
                return;
            }
            if let Ok(path) = CString16::try_from(path) {
                entries[os].push(Target {
                    volume: index + 1,
                    device,
                    path,
                });
            }
        };
        for (os, paths) in PATHS.iter().enumerate() {
            for path in *paths {
                if open(&mut root, path)
                    .and_then(FileHandle::into_regular_file)
                    .is_some()
                {
                    add(os, path);
                }
            }
        }
        // A unified kernel image carries its own initrd and command line.
        if let Some(mut dir) = open(&mut root, r"\EFI\Linux").and_then(FileHandle::into_directory) {
            while let Ok(Some(info)) = dir.read_entry_boxed() {
                let name = info.file_name().to_string();
                if info.is_regular_file() && name.to_ascii_lowercase().ends_with(".efi") {
                    add(2, &format!(r"\EFI\Linux\{name}"));
                }
            }
        }
        if let Some(os) = removable(&mut root) {
            add(os, FALLBACK);
        }
    }
    entries
}

impl Target {
    pub fn start(&self) -> uefi::Result {
        // Keep the volume's full device path so the child can find its own files.
        let mut buf = Vec::new();
        let mut builder = DevicePathBuilder::with_vec(&mut buf);
        for node in self.device.device_path()?.node_iter() {
            builder = builder.push(&node).map_err(|_| Status::BAD_BUFFER_SIZE)?;
        }
        let device_path = builder
            .push(&FilePath {
                path_name: &self.path,
            })
            .and_then(|path| path.finalize())
            .map_err(|_| Status::BAD_BUFFER_SIZE)?;
        let child = boot::load_image(
            boot::image_handle(),
            LoadImageSource::FromDevicePath {
                device_path,
                boot_policy: BootPolicy::ExactMatch,
            },
        )?;
        boot::start_image(child)
    }
}
