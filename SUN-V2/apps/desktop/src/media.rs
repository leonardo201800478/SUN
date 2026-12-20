use std::{
    fs::File,
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::Arc,
};

use zip::ZipArchive;

const MAX_ROM_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_EXPANDED_BYTES: u128 = 128 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomSelection {
    pub path: PathBuf,
    pub bytes: Arc<[u8]>,
}

impl RomSelection {
    pub fn size_bytes(&self) -> usize {
        self.bytes.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    UnsupportedExtension,
    NotAFile,
    EmptyFile,
    RomTooLarge,
    ArchiveTooLarge,
    TooManyArchiveEntries,
    NoSupportedRom,
    AmbiguousRom,
    InvalidEntryPath,
    EncryptedEntry,
    FileChanged,
    Metadata(String),
    InvalidArchive(String),
    Read(String),
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedExtension => {
                formatter.write_str("Formato não suportado. Selecione .sms, .bin ou .zip.")
            }
            Self::NotAFile => {
                formatter.write_str("O caminho selecionado não é um arquivo regular.")
            }
            Self::EmptyFile => formatter.write_str("O arquivo selecionado está vazio."),
            Self::RomTooLarge => formatter.write_str("A imagem excede o limite local de 32 MiB."),
            Self::ArchiveTooLarge => {
                formatter.write_str("O arquivo ZIP excede o limite local de 64 MiB.")
            }
            Self::TooManyArchiveEntries => {
                formatter.write_str("O ZIP excede o limite local de 1024 entradas.")
            }
            Self::NoSupportedRom => {
                formatter.write_str("O ZIP não contém uma entrada .sms ou .bin.")
            }
            Self::AmbiguousRom => formatter.write_str(
                "O ZIP contém mais de uma ROM compatível; selecione um arquivo sem ambiguidade.",
            ),
            Self::InvalidEntryPath => {
                formatter.write_str("O ZIP contém um caminho de entrada inválido ou inseguro.")
            }
            Self::EncryptedEntry => {
                formatter.write_str("ROMs compactadas com criptografia não são suportadas.")
            }
            Self::FileChanged => {
                formatter.write_str("O arquivo mudou durante a leitura; selecione-o novamente.")
            }
            Self::Metadata(message) => {
                write!(formatter, "Não foi possível consultar o arquivo: {message}")
            }
            Self::InvalidArchive(message) => {
                write!(formatter, "ZIP inválido ou inconsistente: {message}")
            }
            Self::Read(message) => write!(formatter, "Falha ao ler a ROM: {message}"),
        }
    }
}

impl std::error::Error for MediaError {}

pub fn inspect_rom(path: &Path) -> Result<RomSelection, MediaError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);

    let media_kind = match extension.as_deref() {
        Some("sms" | "bin") => "raw",
        Some("zip") => "zip",
        _ => return Err(MediaError::UnsupportedExtension),
    };

    let file = File::open(path).map_err(|error| MediaError::Metadata(error.to_string()))?;
    let metadata = file
        .metadata()
        .map_err(|error| MediaError::Metadata(error.to_string()))?;

    if !metadata.is_file() {
        return Err(MediaError::NotAFile);
    }
    if metadata.len() == 0 {
        return Err(MediaError::EmptyFile);
    }

    let bytes = match media_kind {
        "raw" => read_raw_rom(file, metadata.len())?,
        "zip" => {
            if metadata.len() > MAX_ARCHIVE_BYTES {
                return Err(MediaError::ArchiveTooLarge);
            }
            read_zip_rom(file)?
        }
        _ => return Err(MediaError::UnsupportedExtension),
    };

    Ok(RomSelection {
        path: path.to_path_buf(),
        bytes,
    })
}

fn read_raw_rom(file: File, expected_size: u64) -> Result<Arc<[u8]>, MediaError> {
    if expected_size > MAX_ROM_BYTES {
        return Err(MediaError::RomTooLarge);
    }

    let mut bytes = Vec::with_capacity(expected_size as usize);
    file.take(MAX_ROM_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| MediaError::Read(error.to_string()))?;

    if bytes.is_empty() {
        return Err(MediaError::EmptyFile);
    }
    if bytes.len() as u64 > MAX_ROM_BYTES {
        return Err(MediaError::RomTooLarge);
    }
    if bytes.len() as u64 != expected_size {
        return Err(MediaError::FileChanged);
    }

    Ok(Arc::from(bytes))
}

fn read_zip_rom<R: Read + Seek>(reader: R) -> Result<Arc<[u8]>, MediaError> {
    let mut archive =
        ZipArchive::new(reader).map_err(|error| MediaError::InvalidArchive(error.to_string()))?;

    if archive.is_empty() {
        return Err(MediaError::NoSupportedRom);
    }
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(MediaError::TooManyArchiveEntries);
    }
    if archive.has_duplicate_names() {
        return Err(MediaError::InvalidArchive(
            "nomes de entrada duplicados".to_owned(),
        ));
    }
    archive
        .validate_header_consistency()
        .map_err(|error| MediaError::InvalidArchive(error.to_string()))?;

    if archive
        .decompressed_size()
        .is_some_and(|size| size > MAX_ARCHIVE_EXPANDED_BYTES)
    {
        return Err(MediaError::ArchiveTooLarge);
    }

    let mut candidate = None;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| MediaError::InvalidArchive(error.to_string()))?;
        if !entry.is_file() {
            continue;
        }

        let name = entry
            .name()
            .map_err(|error| MediaError::InvalidArchive(error.to_string()))?;
        if !is_supported_rom_name(name.as_ref()) {
            continue;
        }
        if entry.enclosed_name().is_none() {
            return Err(MediaError::InvalidEntryPath);
        }
        if entry.encrypted() {
            return Err(MediaError::EncryptedEntry);
        }
        if entry.size() > MAX_ROM_BYTES {
            return Err(MediaError::RomTooLarge);
        }
        if candidate.replace((index, entry.size())).is_some() {
            return Err(MediaError::AmbiguousRom);
        }
    }

    let (index, declared_size) = candidate.ok_or(MediaError::NoSupportedRom)?;
    let mut entry = archive
        .by_index(index)
        .map_err(|error| MediaError::InvalidArchive(error.to_string()))?;
    let mut bytes = Vec::with_capacity(declared_size as usize);
    entry
        .by_ref()
        .take(MAX_ROM_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| MediaError::Read(error.to_string()))?;

    if bytes.is_empty() {
        return Err(MediaError::EmptyFile);
    }
    if bytes.len() as u64 > MAX_ROM_BYTES {
        return Err(MediaError::RomTooLarge);
    }
    if bytes.len() as u64 != declared_size {
        return Err(MediaError::InvalidArchive(
            "tamanho descompactado divergente do diretório central".to_owned(),
        ));
    }

    Ok(Arc::from(bytes))
}

fn is_supported_rom_name(name: &str) -> bool {
    let file_name = name
        .rsplit(|character| character == '/' || character == '\\')
        .next()
        .unwrap_or(name);
    file_name
        .rsplit_once('.')
        .map(|(_, extension)| matches!(extension.to_ascii_lowercase().as_str(), "sms" | "bin"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{MediaError, inspect_rom, is_supported_rom_name, read_zip_rom};
    use std::{
        io::{Cursor, Write},
        path::Path,
    };
    use zip::{CompressionMethod, write::SimpleFileOptions, write::ZipWriter};

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, bytes) in entries {
            writer.start_file(*name, options.clone()).unwrap();
            writer.write_all(bytes).unwrap();
        }

        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn supported_extensions_are_case_insensitive() {
        for name in [
            "game.sms",
            "GAME.SMS",
            "game.bin",
            "GAME.BIN",
            "folder/game.sms",
        ] {
            assert!(is_supported_rom_name(name));
        }
        assert!(!is_supported_rom_name("readme.txt"));
        assert!(!is_supported_rom_name("folder/"));
    }

    #[test]
    fn unsupported_extension_is_rejected_before_opening_the_path() {
        assert_eq!(
            inspect_rom(Path::new("file-does-not-exist.iso")),
            Err(MediaError::UnsupportedExtension)
        );
    }

    #[test]
    fn one_supported_rom_is_read_without_extracting_archive_paths() {
        let archive = make_zip(&[
            ("metadata/readme.txt", b"not a ROM"),
            ("cart/game.sms", b"SMS-ROM"),
        ]);

        let bytes = read_zip_rom(Cursor::new(archive)).unwrap();
        assert_eq!(bytes.as_ref(), b"SMS-ROM");
    }

    #[test]
    fn archives_with_multiple_rom_candidates_fail_closed() {
        let archive = make_zip(&[("one.sms", b"first"), ("two.bin", b"second")]);

        assert_eq!(
            read_zip_rom(Cursor::new(archive)),
            Err(MediaError::AmbiguousRom)
        );
    }

    #[test]
    fn archives_without_supported_roms_are_rejected() {
        let archive = make_zip(&[("readme.txt", b"not a ROM")]);
        assert_eq!(
            read_zip_rom(Cursor::new(archive)),
            Err(MediaError::NoSupportedRom)
        );
    }

    #[test]
    fn archive_path_traversal_is_rejected_without_extracting_files() {
        let archive = make_zip(&[("../game.sms", b"SMS-ROM")]);
        assert_eq!(
            read_zip_rom(Cursor::new(archive)),
            Err(MediaError::InvalidEntryPath)
        );
    }
}
