use std::path::Path;

use sun_sms_runtime::{SmsRuntimeMedia, SmsRuntimeMediaError};

#[derive(Debug)]
pub enum MediaError {
    UnsupportedExtension,
    Runtime(SmsRuntimeMediaError),
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedExtension => {
                formatter.write_str("Formato não suportado. Selecione .sms, .sg, .sc ou .bin.")
            }
            Self::Runtime(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for MediaError {}

/// Load the selected cartridge through the runtime media layer.
///
/// Extension filtering is a host UX rule only. The runtime owns file loading,
/// immutable bytes and content identity; it does not infer mapper or boot state.
pub fn load_rom(path: &Path) -> Result<SmsRuntimeMedia, MediaError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);

    if !matches!(extension.as_deref(), Some("sms" | "sg" | "sc" | "bin")) {
        return Err(MediaError::UnsupportedExtension);
    }

    SmsRuntimeMedia::read_file(path).map_err(MediaError::Runtime)
}

#[cfg(test)]
mod tests {
    use super::{MediaError, load_rom};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_TEST_FILE: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_path(extension: &str) -> PathBuf {
        let sequence = NEXT_TEST_FILE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "sun-desktop-media-test-{}-{sequence}.{extension}",
            std::process::id()
        ))
    }

    #[test]
    fn unsupported_extensions_are_rejected_before_file_access() {
        assert!(matches!(
            load_rom(&PathBuf::from("game.zip")),
            Err(MediaError::UnsupportedExtension)
        ));
    }

    #[test]
    fn selected_rom_is_loaded_into_runtime_owned_immutable_media() {
        let path = unique_temp_path("sms");
        fs::write(&path, vec![0xA5; 0x4000]).unwrap();

        let media = load_rom(&path).unwrap();

        assert_eq!(media.source(), path.as_path());
        assert_eq!(media.size_bytes(), 0x4000);
        assert_eq!(media.sha256_hex().len(), 64);
        assert_eq!(media.sha1_hex().len(), 40);
        assert!(media.header().is_none());

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn empty_rom_is_rejected_by_runtime_media_loader() {
        let path = unique_temp_path("sms");
        fs::write(&path, b"").unwrap();

        assert!(matches!(load_rom(&path), Err(MediaError::Runtime(_))));

        fs::remove_file(path).unwrap();
    }
}
