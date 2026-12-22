use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomSelection {
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    UnsupportedExtension,
    NotAFile,
    EmptyFile,
    Metadata(String),
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedExtension => {
                formatter.write_str("Formato não suportado. Selecione .sms ou .bin.")
            }
            Self::NotAFile => {
                formatter.write_str("O caminho selecionado não é um arquivo regular.")
            }
            Self::EmptyFile => formatter.write_str("O arquivo selecionado está vazio."),
            Self::Metadata(message) => {
                write!(formatter, "Não foi possível consultar o arquivo: {message}")
            }
        }
    }
}

impl std::error::Error for MediaError {}

pub fn inspect_rom(path: &Path) -> Result<RomSelection, MediaError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);

    if !matches!(extension.as_deref(), Some("sms" | "bin")) {
        return Err(MediaError::UnsupportedExtension);
    }

    let metadata =
        std::fs::metadata(path).map_err(|error| MediaError::Metadata(error.to_string()))?;
    if !metadata.is_file() {
        return Err(MediaError::NotAFile);
    }
    if metadata.len() == 0 {
        return Err(MediaError::EmptyFile);
    }

    Ok(RomSelection {
        path: path.to_path_buf(),
        size_bytes: metadata.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::{MediaError, inspect_rom};
    use std::{
        fs,
        path::{Path, PathBuf},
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
        assert_eq!(
            inspect_rom(Path::new("game.zip")),
            Err(MediaError::UnsupportedExtension)
        );
    }

    #[test]
    fn inspect_rom_accepts_case_insensitive_extensions_and_reports_size() {
        for extension in ["sms", "SMS", "bin", "BIN"] {
            let path = unique_temp_path(extension);
            fs::write(&path, [0xAA, 0x55, 0x00]).unwrap();

            let selection = inspect_rom(&path).unwrap();

            assert_eq!(selection.path, path);
            assert_eq!(selection.size_bytes, 3);
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn inspect_rom_rejects_empty_files() {
        let path = unique_temp_path("sms");
        fs::write(&path, b"").unwrap();

        assert_eq!(inspect_rom(&path), Err(MediaError::EmptyFile));

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn inspect_rom_rejects_directories_with_supported_extensions() {
        let path = unique_temp_path("sms");
        fs::create_dir(&path).unwrap();

        assert_eq!(inspect_rom(&path), Err(MediaError::NotAFile));

        fs::remove_dir(path).unwrap();
    }

    #[test]
    fn inspect_rom_reports_missing_files() {
        let path = unique_temp_path("sms");

        assert!(matches!(
            inspect_rom(&path),
            Err(MediaError::Metadata(_))
        ));
    }
}
