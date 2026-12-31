use std::{fs, io::Read, path::Path};

use flate2::read::DeflateDecoder;
use sun_sms_runtime::{SmsRuntimeMedia, SmsRuntimeMediaError};

const SUPPORTED_ROM_EXTENSIONS: [&str; 5] = ["sms", "gg", "sg", "sc", "bin"];

#[derive(Debug)]
pub enum MediaError {
    UnsupportedExtension,
    ZipError(String),
    Runtime(SmsRuntimeMediaError),
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedExtension => formatter
                .write_str("Formato não suportado. Selecione .sms, .gg, .sg, .sc, .bin ou .zip."),
            Self::ZipError(msg) => write!(formatter, "Erro ao abrir arquivo .zip: {msg}"),
            Self::Runtime(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for MediaError {}

/// Load the selected cartridge through the runtime media layer, transparently
/// extracting the first supported ROM (`.sms`, `.sg`, `.sc`, `.bin`) from `.zip` archives.
pub fn load_rom(path: &Path) -> Result<SmsRuntimeMedia, MediaError> {
    load_rom_with_extension_hint(path).map(|(media, _)| media)
}

/// Load a ROM (raw or inside `.zip`) and return both the immutable media and the
/// effective lowercase ROM extension (e.g. `"sg"` for a `.sg` file inside a `.zip`).
pub fn load_rom_with_extension_hint(path: &Path) -> Result<(SmsRuntimeMedia, String), MediaError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if extension == "zip" {
        let archive_bytes = fs::read(path).map_err(|e| MediaError::ZipError(e.to_string()))?;
        let (inner_ext, rom_bytes) = extract_first_rom_from_zip(&archive_bytes)?;
        let media = SmsRuntimeMedia::from_bytes(path.to_path_buf(), rom_bytes)
            .map_err(MediaError::Runtime)?;
        return Ok((media, inner_ext));
    }

    if !SUPPORTED_ROM_EXTENSIONS.contains(&extension.as_str()) {
        return Err(MediaError::UnsupportedExtension);
    }

    let media = SmsRuntimeMedia::read_file(path).map_err(MediaError::Runtime)?;
    Ok((media, extension))
}

fn read_u16_le(data: &[u8], offset: usize) -> Option<u16> {
    let slice = data.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let slice = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Pure-Rust ZIP reader using the Central Directory (supports Stored=0 and Deflate=8).
fn extract_first_rom_from_zip(data: &[u8]) -> Result<(String, Vec<u8>), MediaError> {
    // Locate End of Central Directory (EOCD) signature 0x06054B50 from the tail.
    if data.len() < 22 {
        return Err(MediaError::ZipError("arquivo ZIP incompleto".to_owned()));
    }
    let min_pos = data.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    for pos in (min_pos..=data.len() - 22).rev() {
        if read_u32_le(data, pos) == Some(0x0605_4B50) {
            eocd_pos = Some(pos);
            break;
        }
    }
    let eocd = eocd_pos
        .ok_or_else(|| MediaError::ZipError("cabeçalho ZIP (EOCD) não encontrado".to_owned()))?;

    let entry_count = usize::from(read_u16_le(data, eocd + 10).unwrap_or(0));
    let cd_offset = read_u32_le(data, eocd + 16).unwrap_or(0) as usize;
    let mut cursor = cd_offset;

    for _ in 0..entry_count {
        if read_u32_le(data, cursor) != Some(0x0201_4B50) {
            break;
        }
        let method = read_u16_le(data, cursor + 10)
            .ok_or_else(|| MediaError::ZipError("entrada ZIP truncada".to_owned()))?;
        let comp_size = read_u32_le(data, cursor + 20)
            .ok_or_else(|| MediaError::ZipError("tamanho comprimido inválido".to_owned()))?
            as usize;
        let uncomp_size = read_u32_le(data, cursor + 24)
            .ok_or_else(|| MediaError::ZipError("tamanho descomprimido inválido".to_owned()))?
            as usize;
        let name_len = usize::from(read_u16_le(data, cursor + 28).unwrap_or(0));
        let extra_len = usize::from(read_u16_le(data, cursor + 30).unwrap_or(0));
        let comment_len = usize::from(read_u16_le(data, cursor + 32).unwrap_or(0));
        let local_offset = read_u32_le(data, cursor + 42)
            .ok_or_else(|| MediaError::ZipError("offset local inválido".to_owned()))?
            as usize;

        let name_bytes = data
            .get(cursor + 46..cursor + 46 + name_len)
            .ok_or_else(|| MediaError::ZipError("nome de entrada ZIP truncado".to_owned()))?;
        let entry_name = String::from_utf8_lossy(name_bytes);
        cursor = cursor
            .saturating_add(46)
            .saturating_add(name_len)
            .saturating_add(extra_len)
            .saturating_add(comment_len);

        let inner_ext = Path::new(entry_name.as_ref())
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !SUPPORTED_ROM_EXTENSIONS.contains(&inner_ext.as_str()) {
            continue;
        }
        if uncomp_size == 0 || uncomp_size > 16 * 1024 * 1024 {
            return Err(MediaError::ZipError(format!(
                "tamanho de ROM inválido no ZIP ({uncomp_size} bytes)"
            )));
        }

        // Read Local File Header to find exact compressed payload start.
        if read_u32_le(data, local_offset) != Some(0x0403_4B50) {
            return Err(MediaError::ZipError(
                "cabeçalho local de entrada ZIP inválido".to_owned(),
            ));
        }
        let local_name_len = usize::from(read_u16_le(data, local_offset + 26).unwrap_or(0));
        let local_extra_len = usize::from(read_u16_le(data, local_offset + 28).unwrap_or(0));
        let payload_start = local_offset
            .saturating_add(30)
            .saturating_add(local_name_len)
            .saturating_add(local_extra_len);
        let payload = data
            .get(payload_start..payload_start.saturating_add(comp_size))
            .ok_or_else(|| MediaError::ZipError("dados comprimidos truncados no ZIP".to_owned()))?;

        let rom_bytes = match method {
            0 => payload.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(payload);
                let mut out = Vec::with_capacity(uncomp_size);
                decoder.read_to_end(&mut out).map_err(|e| {
                    MediaError::ZipError(format!("falha ao descomprimir Deflate: {e}"))
                })?;
                out
            }
            other => {
                return Err(MediaError::ZipError(format!(
                    "método de compressão ZIP não suportado ({other}); use Store ou Deflate"
                )));
            }
        };
        return Ok((inner_ext, rom_bytes));
    }

    Err(MediaError::ZipError(
        "nenhuma ROM suportada (.sms, .sg, .sc, .bin) encontrada no arquivo .zip".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{MediaError, load_rom, load_rom_with_extension_hint};
    use flate2::{Compression, write::DeflateEncoder};
    use std::{
        fs,
        io::Write,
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

    fn build_minimal_zip(entry_name: &str, payload: &[u8], deflate: bool) -> Vec<u8> {
        let (method, compressed) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(payload).unwrap();
            (8_u16, enc.finish().unwrap())
        } else {
            (0_u16, payload.to_vec())
        };
        let name_bytes = entry_name.as_bytes();
        let mut out = Vec::new();
        // Local File Header
        out.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&compressed);

        let cd_offset = out.len() as u32;
        // Central Directory Header
        out.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(name_bytes);
        let cd_size = out.len() as u32 - cd_offset;

        // EOCD
        out.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out
    }

    #[test]
    fn unsupported_extensions_are_rejected_before_file_access() {
        assert!(matches!(
            load_rom(&PathBuf::from("game.txt")),
            Err(MediaError::UnsupportedExtension)
        ));
    }

    #[test]
    fn zip_archives_extract_deflated_sg1000_and_sms_roms_with_extension_hint() {
        let path = unique_temp_path("zip");
        let payload = vec![0x5A; 0x4000];
        let zip_bytes = build_minimal_zip("Castle (Japan).sg", &payload, true);
        fs::write(&path, zip_bytes).unwrap();

        let (media, hint) = load_rom_with_extension_hint(&path).unwrap();
        assert_eq!(hint, "sg");
        assert_eq!(media.size_bytes(), 0x4000);
        assert_eq!(media.rom_bytes(), payload.as_slice());

        fs::remove_file(path).unwrap();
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
