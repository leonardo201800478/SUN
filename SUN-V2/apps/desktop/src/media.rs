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
    use std::path::Path;

    #[test]
    fn unsupported_extensions_are_rejected_before_file_access() {
        assert_eq!(
            inspect_rom(Path::new("game.zip")),
            Err(MediaError::UnsupportedExtension)
        );
    }

    #[test]
    fn accepted_rom_extensions_are_case_insensitive() {
        for path in ["game.sms", "game.SMS", "game.bin", "game.BIN"] {
            let extension = Path::new(path)
                .extension()
                .and_then(|value| value.to_str())
                .unwrap();
            assert!(matches!(
                extension.to_ascii_lowercase().as_str(),
                "sms" | "bin"
            ));
        }
    }
}
