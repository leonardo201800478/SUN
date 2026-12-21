//! No-Intro DAT parsing and content-based SMS ROM identification.
//!
//! SHA-1 is retained only for interoperability with the historical No-Intro DAT
//! format. SHA-256 remains the primary immutable image identity in SUN.

use crate::{Cartridge, CartridgeImage};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion, escape};
use std::error::Error;
use std::fmt::{Display, Formatter};

pub const SMS_DAT_VERSION: &str = "20261013-064924";
const SMS_DAT_XML: &str = include_str!(
    "../../../../dats/Sega - Master System - Mark III (Parent-Clone) (20261013-064924).dat"
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatRomEntry {
    pub name: String,
    pub size_bytes: usize,
    pub crc32: u32,
    pub md5: Option<String>,
    pub sha1: String,
    pub status: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatGameEntry {
    pub name: String,
    pub roms: Vec<DatRomEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoIntroDat {
    pub name: Option<String>,
    pub version: Option<String>,
    pub entries: Vec<DatGameEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatParseError {
    Xml(String),
    MissingAttribute {
        element: &'static str,
        attribute: &'static str,
    },
    InvalidInteger {
        field: &'static str,
        value: String,
    },
    InvalidHex {
        field: &'static str,
        value: String,
    },
    RomOutsideGame,
}
impl Display for DatParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "invalid No-Intro XML: {error}"),
            Self::MissingAttribute { element, attribute } => {
                write!(f, "DAT {element} is missing required attribute {attribute}")
            }
            Self::InvalidInteger { field, value } => {
                write!(f, "invalid DAT integer {field}={value}")
            }
            Self::InvalidHex { field, value } => {
                write!(f, "invalid DAT hexadecimal {field}={value}")
            }
            Self::RomOutsideGame => f.write_str("DAT ROM entry appears outside a game"),
        }
    }
}
impl Error for DatParseError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatIdentifyError {
    AmbiguousIdentity { matches: usize },
}
impl Display for DatIdentifyError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AmbiguousIdentity { matches } => {
                write!(f, "ROM fingerprint matches {matches} No-Intro entries")
            }
        }
    }
}
impl Error for DatIdentifyError {}

impl NoIntroDat {
    /// Parse an externally supplied No-Intro XML DAT without using filenames as identity.
    pub fn parse(xml: &str) -> Result<Self, DatParseError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);

        let mut name = None;
        let mut version = None;
        let mut header_field = None;
        let mut in_header = false;
        let mut current_game: Option<DatGameEntry> = None;
        let mut current_rom: Option<DatRomEntry> = None;
        let mut entries = Vec::new();

        loop {
            match reader.read_event() {
                Ok(Event::Start(element)) => match element.name().as_ref() {
                    b"header" => in_header = true,
                    b"name" if in_header => header_field = Some("name"),
                    b"version" if in_header => header_field = Some("version"),
                    b"game" => {
                        let game_name =
                            required_attribute(&element, reader.decoder(), "game", "name")?;
                        current_game = Some(DatGameEntry {
                            name: game_name,
                            roms: Vec::new(),
                        });
                    }
                    b"rom" => current_rom = Some(parse_rom(&element, reader.decoder())?),
                    _ => {}
                },
                Ok(Event::Empty(element)) => {
                    if element.name().as_ref() == b"rom" {
                        let rom = parse_rom(&element, reader.decoder())?;
                        current_game
                            .as_mut()
                            .ok_or(DatParseError::RomOutsideGame)?
                            .roms
                            .push(rom);
                    }
                }
                Ok(Event::Text(text)) => {
                    if let Some(field) = header_field {
                        let decoded = text
                            .decode()
                            .map_err(|error| DatParseError::Xml(error.to_string()))?;
                        let value = escape::unescape(&decoded)
                            .map_err(|error| DatParseError::Xml(error.to_string()))?
                            .into_owned();
                        match field {
                            "name" => name = Some(value),
                            "version" => version = Some(value),
                            _ => {}
                        }
                    }
                }
                Ok(Event::End(element)) => match element.name().as_ref() {
                    b"header" => in_header = false,
                    b"name" | b"version" => header_field = None,
                    b"rom" => {
                        if let Some(rom) = current_rom.take() {
                            current_game
                                .as_mut()
                                .ok_or(DatParseError::RomOutsideGame)?
                                .roms
                                .push(rom);
                        }
                    }
                    b"game" => {
                        if let Some(game) = current_game.take() {
                            entries.push(game);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Ok(_) => {}
                Err(error) => return Err(DatParseError::Xml(error.to_string())),
            }
        }

        Ok(Self {
            name,
            version,
            entries,
        })
    }

    /// Parse the repository-pinned SMS No-Intro DAT.
    pub fn sms_default() -> Result<Self, DatParseError> {
        Self::parse(SMS_DAT_XML)
    }

    /// Return the first DAT row for metadata browsing; use identify_image or
    /// identify_cartridge for collision-safe content identification.
    pub fn find_sha1(&self, sha1: &str) -> Option<(&DatGameEntry, &DatRomEntry)> {
        self.entries.iter().find_map(|game| {
            game.roms
                .iter()
                .find(|rom| rom.sha1.eq_ignore_ascii_case(sha1))
                .map(|rom| (game, rom))
        })
    }

    /// Identify a loaded image by exact size, CRC-32 and No-Intro SHA-1.
    /// SHA-1 is a compatibility fingerprint only; use the image SHA-256 for
    /// immutable session identity and integrity checks.
    pub fn identify_image(
        &self,
        image: &CartridgeImage,
    ) -> Result<Option<(&DatGameEntry, &DatRomEntry)>, DatIdentifyError> {
        self.identify_fingerprints(image.as_bytes().len(), image.crc32(), &image.sha1_hex())
    }

    /// Identify a mapped cartridge without copying its ROM backing.
    pub fn identify_cartridge(
        &self,
        cartridge: &Cartridge,
    ) -> Result<Option<(&DatGameEntry, &DatRomEntry)>, DatIdentifyError> {
        self.identify_fingerprints(
            cartridge.rom_len(),
            cartridge.rom_crc32(),
            &cartridge.rom_sha1_hex(),
        )
    }

    /// Match all three No-Intro fields and reject collisions instead of selecting
    /// the first filename/game entry returned by DAT order.
    pub fn identify_fingerprints(
        &self,
        size_bytes: usize,
        crc32: u32,
        sha1: &str,
    ) -> Result<Option<(&DatGameEntry, &DatRomEntry)>, DatIdentifyError> {
        let mut matches = self.entries.iter().flat_map(|game| {
            game.roms
                .iter()
                .filter(move |rom| {
                    rom.size_bytes == size_bytes
                        && rom.crc32 == crc32
                        && rom.sha1.eq_ignore_ascii_case(sha1)
                })
                .map(move |rom| (game, rom))
        });
        let Some(first) = matches.next() else {
            return Ok(None);
        };
        let mut count = 1;
        for _ in matches {
            count += 1;
        }
        if count > 1 {
            return Err(DatIdentifyError::AmbiguousIdentity { matches: count });
        }
        Ok(Some(first))
    }
}

fn required_attribute(
    element: &BytesStart<'_>,
    decoder: quick_xml::encoding::Decoder,
    element_name: &'static str,
    attribute_name: &'static str,
) -> Result<String, DatParseError> {
    optional_attribute(element, decoder, attribute_name)?.ok_or(DatParseError::MissingAttribute {
        element: element_name,
        attribute: attribute_name,
    })
}

fn optional_attribute(
    element: &BytesStart<'_>,
    decoder: quick_xml::encoding::Decoder,
    attribute_name: &'static str,
) -> Result<Option<String>, DatParseError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| DatParseError::Xml(error.to_string()))?;
        if attribute.key.as_ref() == attribute_name.as_bytes() {
            let value = attribute
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, decoder)
                .map_err(|error| DatParseError::Xml(error.to_string()))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

fn parse_rom(
    element: &BytesStart<'_>,
    decoder: quick_xml::encoding::Decoder,
) -> Result<DatRomEntry, DatParseError> {
    let name = required_attribute(element, decoder, "rom", "name")?;
    let size_text = required_attribute(element, decoder, "rom", "size")?;
    let crc_text = required_attribute(element, decoder, "rom", "crc")?;
    let sha1 = required_attribute(element, decoder, "rom", "sha1")?.to_ascii_lowercase();
    let md5 = optional_attribute(element, decoder, "md5")?;
    let status = optional_attribute(element, decoder, "status")?;

    let size_bytes = size_text
        .parse::<usize>()
        .map_err(|_| DatParseError::InvalidInteger {
            field: "size",
            value: size_text,
        })?;
    let crc32 = u32::from_str_radix(&crc_text, 16).map_err(|_| DatParseError::InvalidHex {
        field: "crc",
        value: crc_text,
    })?;
    if sha1.len() != 40 || !sha1.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(DatParseError::InvalidHex {
            field: "sha1",
            value: sha1,
        });
    }
    Ok(DatRomEntry {
        name,
        size_bytes,
        crc32,
        md5,
        sha1,
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_dat_and_matches_exact_content_fingerprints() {
        let xml = r#"
            <datafile>
              <header><name>Example</name><version>2026.01</version></header>
              <game name="Example Game">
                <rom name="example.sms" size="3" crc="352441C2"
                     sha1="a9993e364706816aba3e25717850c26c9cd0d89d"
                     status="verified" />
              </game>
            </datafile>
        "#;
        let dat = NoIntroDat::parse(xml).unwrap();
        assert_eq!(dat.name.as_deref(), Some("Example"));
        assert_eq!(dat.version.as_deref(), Some("2026.01"));
        let image = CartridgeImage::from_bytes(b"abc".to_vec()).unwrap();
        let (game, rom) = dat.identify_image(&image).unwrap().unwrap();
        assert_eq!(game.name, "Example Game");
        assert_eq!(rom.size_bytes, 3);
        assert_eq!(image.sha1_hex(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let cartridge = Cartridge::new_linear(b"abc".to_vec()).unwrap();
        let (mapped_game, mapped_rom) = dat.identify_cartridge(&cartridge).unwrap().unwrap();
        assert_eq!(mapped_game.name, game.name);
        assert_eq!(mapped_rom.name, rom.name);
    }

    #[test]
    fn refuses_ambiguous_fingerprint_matches() {
        let xml = r#"
            <datafile>
              <game name="First">
                <rom name="first.sms" size="3" crc="352441C2"
                     sha1="a9993e364706816aba3e25717850c26c9cd0d89d" />
              </game>
              <game name="Second">
                <rom name="second.sms" size="3" crc="352441C2"
                     sha1="a9993e364706816aba3e25717850c26c9cd0d89d" />
              </game>
            </datafile>
        "#;
        let dat = NoIntroDat::parse(xml).unwrap();
        let image = CartridgeImage::from_bytes(b"abc".to_vec()).unwrap();
        assert_eq!(
            dat.identify_image(&image),
            Err(DatIdentifyError::AmbiguousIdentity { matches: 2 })
        );
    }

    #[test]
    fn parses_repository_sms_dat_version_and_catalog_size() {
        let dat = NoIntroDat::sms_default().unwrap();
        assert_eq!(dat.version.as_deref(), Some(SMS_DAT_VERSION));
        assert!(dat.entries.len() > 500);
        assert!(
            dat.find_sha1("a8c1b39a2e41137835eda6a5de6d46dd9fadbaf2")
                .is_some()
        );
    }
}
