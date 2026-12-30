//! Content-verified SMS battery-backed SRAM profiles and host persistence.
//!
//! This module is desktop-only. File operations are performed at session
//! lifecycle boundaries, never from the emulated CPU, mapper, bus or CHRONOS.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use sun_sms_runtime::{CartridgeSramSize, SmsRuntimeMedia};

/// Exact SHA-1 identities with verified Sega Standard mapper, battery-backed 8 KiB SRAM.
/// Evidence basis: archived cartridge audit joined to No-Intro DAT and MAME.
const BATTERY_SRAM_8K_SHA1: &[&str] = &[
    "fbda0486b393708a89756bb57d116ad6007484e4", // Golden Axe Warrior
    "d0b964dd7cd8ccdd730de4d8e4bb2e87bea7686e", // Golfamania
    "f952406bca4918ee91a89b27e949e224eae96d85", // Miracle Warriors
    "8dd7bb4f666f70f7f57687823d0068c9100af8e5", // Monopoly
    "6bad7176011dd4bbd007498d167399daacde173d", // Monopoly Rev A
    "8762239c339a084dfb8443cc38515301476bde28", // Penguin Land
    "07fcf297be4f4c9d92cd3f119a7ac48467e06838", // Phantasy Star USA/Europe Rev A
    "fd8dad6acb6fa75dc8e9bbaea2a7e9fd486fc2dd", // Phantasy Star Brazil
    "c9a40ddd217c58dddcd6b5c0fe66c3a50d3e68e4", // Phantasy Star Japan
    "257ca76ebcd54c75a414ca7ce968fa59ea42f150", // Phantasy Star USA/Europe
    "a90e21e5961bcf2e10b715a009c04e7c2017a3b1", // Ultima IV
    "614b589080b732e17cc0d253e17216a72a268955", // Ys Japan
    "e73e836c353543e9f48315410b0d72278899ff59", // Ys The Vanished Omens
];

/// Return persistent SRAM capacity only for exact, evidence-backed ROM identities.
pub fn verified_battery_sram_size(media: &SmsRuntimeMedia) -> Option<CartridgeSramSize> {
    let sha1 = media.sha1_hex();
    verified_battery_sram_size_for_sha1(&sha1)
}

fn verified_battery_sram_size_for_sha1(sha1: &str) -> Option<CartridgeSramSize> {
    BATTERY_SRAM_8K_SHA1
        .contains(&sha1)
        .then_some(CartridgeSramSize::KiB8)
}

/// Resolve the default host save directory when the user has not configured one.
pub fn effective_directory(configured: &str) -> PathBuf {
    if !configured.trim().is_empty() {
        return PathBuf::from(configured);
    }
    if let Some(app_data) = std::env::var_os("APPDATA") {
        return PathBuf::from(app_data).join("SUN Emulator V2").join("Saves");
    }
    if let Some(local_data) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local_data).join("SUN Emulator V2").join("Saves");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".local")
        .join("share")
        .join("sun-emulator-v2")
        .join("Saves")
}

/// Derive a save filename from the ROM file stem and the SRAM extension.
pub fn save_path(directory: &Path, rom_path: &Path) -> Option<PathBuf> {
    let stem = rom_path.file_stem()?;
    let mut filename = stem.to_os_string();
    filename.push(".srm");
    Some(directory.join(filename))
}

/// Load an existing raw SRAM image. Missing means first run; wrong-size and
/// unreadable files are errors rather than silently replacing saved progress.
pub fn load(path: &Path, expected_size: usize) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) if bytes.len() == expected_size => Ok(Some(bytes)),
        Ok(bytes) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "SRAM {} has {} bytes; expected {}",
                path.display(),
                bytes.len(),
                expected_size
            ),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Atomically replace one SRAM file using a temporary file in the same directory.
pub fn save_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "SRAM path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent)?;
    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(format!(".tmp-{}", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{load, save_atomic, save_path, verified_battery_sram_size_for_sha1};
    use std::{fs, path::Path};

    #[test]
    fn known_battery_sram_roms_include_all_verified_phantasy_star_regions() {
        for sha1 in [
            "07fcf297be4f4c9d92cd3f119a7ac48467e06838",
            "fd8dad6acb6fa75dc8e9bbaea2a7e9fd486fc2dd",
            "c9a40ddd217c58dddcd6b5c0fe66c3a50d3e68e4",
            "257ca76ebcd54c75a414ca7ce968fa59ea42f150",
            "fbda0486b393708a89756bb57d116ad6007484e4",
            "d0b964dd7cd8ccdd730de4d8e4bb2e87bea7686e",
            "f952406bca4918ee91a89b27e949e224eae96d85",
            "8dd7bb4f666f70f7f57687823d0068c9100af8e5",
            "6bad7176011dd4bbd007498d167399daacde173d",
            "8762239c339a084dfb8443cc38515301476bde28",
            "a90e21e5961bcf2e10b715a009c04e7c2017a3b1",
            "614b589080b732e17cc0d253e17216a72a268955",
            "e73e836c353543e9f48315410b0d72278899ff59",
        ] {
            assert_eq!(
                verified_battery_sram_size_for_sha1(sha1),
                Some(super::CartridgeSramSize::KiB8)
            );
        }
        assert_eq!(verified_battery_sram_size_for_sha1("unknown"), None);
        // Evidence-only, unlicensed or volatile RAM identities are intentionally excluded.
        assert_eq!(
            verified_battery_sram_size_for_sha1("52b2aa52a1c96e15869498a8e42b074705070007"),
            None
        );
        assert_eq!(
            verified_battery_sram_size_for_sha1("60e2b6ec69d73dd73c1ef846634942c81800655b"),
            None
        );
    }

    #[test]
    fn save_path_uses_rom_stem_and_srm_extension() {
        assert_eq!(
            save_path(
                Path::new("D:/Saves"),
                Path::new("D:/ROMs/Phantasy Star.sms")
            )
            .unwrap(),
            Path::new("D:/Saves/Phantasy Star.srm")
        );
    }

    #[test]
    fn save_round_trip_and_wrong_size_is_not_silently_reset() {
        let root = std::env::temp_dir().join(format!("sun-sram-test-{}", std::process::id()));
        let path = root.join("Phantasy Star.srm");
        let bytes = vec![0x5A; 8192];
        save_atomic(&path, &bytes).unwrap();
        assert_eq!(load(&path, 8192).unwrap(), Some(bytes));
        assert!(load(&path, 16384).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
