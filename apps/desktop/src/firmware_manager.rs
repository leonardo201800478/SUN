//! SMS firmware manager presentation helpers.
//!
//! This module adapts the V1 region/model selection policy to the V2 catalog.
//! It only filters catalog identities already found by the host-side scanner;
//! it does not load firmware into a machine or authorize a boot plan.

use sun_sms_firmware::{
    SmsFirmwareCatalog, SmsFirmwareConsoleVariant, SmsFirmwareId, SmsFirmwareScanEntry,
    SmsFirmwareScanStatus,
};

/// Return catalogued firmware names found by the scanner and compatible with
/// the selected software region and console variant.
///
/// Only the first deterministic occurrence of a hash is selectable. Duplicate
/// paths remain visible in the scan report but do not create duplicate choices.
pub fn available_firmware_names(
    entries: &[SmsFirmwareScanEntry],
    region: &str,
    console: &str,
) -> Vec<String> {
    let catalog = SmsFirmwareCatalog::sms_default();
    let mut names = Vec::new();
    for scan in entries {
        if scan.status != SmsFirmwareScanStatus::Identified {
            continue;
        }
        let Some(id) = scan.firmware_id else {
            continue;
        };
        let Some(entry) = catalog.descriptor(id) else {
            continue;
        };
        if supports_region(id, region) && supports_console(entry.console, console) {
            names.push(entry.name.to_owned());
        }
    }
    names.sort();
    names.dedup();
    names
}

/// Resolve a persisted stable descriptor ID to the display name used by Slint.
pub fn firmware_name_for_id(id: &str) -> Option<String> {
    SmsFirmwareCatalog::sms_default()
        .entries()
        .iter()
        .find(|entry| entry.descriptor.id() == id)
        .map(|entry| entry.name.to_owned())
}

/// Resolve a selected display name to its stable catalog descriptor ID.
pub fn firmware_id_for_name(name: &str) -> Option<String> {
    SmsFirmwareCatalog::sms_default()
        .entries()
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.descriptor.id().to_owned())
}

/// Return the deterministic first scanned path for a stable firmware descriptor ID.
pub fn firmware_path_for_id(
    entries: &[SmsFirmwareScanEntry],
    descriptor_id: &str,
) -> Option<String> {
    let catalog = SmsFirmwareCatalog::sms_default();
    let id = catalog
        .entries()
        .iter()
        .find(|entry| entry.descriptor.id() == descriptor_id)?
        .id;
    entries
        .iter()
        .find(|entry| {
            entry.status == SmsFirmwareScanStatus::Identified && entry.firmware_id == Some(id)
        })
        .map(|entry| entry.path.to_string_lossy().into_owned())
}

/// Summarize scan outcomes without exposing firmware bytes or full hashes.
pub fn format_scan_report(entries: &[SmsFirmwareScanEntry]) -> String {
    let mut identified = 0usize;
    let mut duplicates = 0usize;
    let mut unknown = 0usize;
    let mut unsupported = 0usize;
    let mut errors = 0usize;
    let mut lines = Vec::new();

    let catalog = SmsFirmwareCatalog::sms_default();
    for entry in entries {
        match &entry.status {
            SmsFirmwareScanStatus::Identified => identified += 1,
            SmsFirmwareScanStatus::DuplicateHash => duplicates += 1,
            SmsFirmwareScanStatus::UnknownContent => unknown += 1,
            SmsFirmwareScanStatus::UnsupportedSize => unsupported += 1,
            SmsFirmwareScanStatus::ReadError(_) => errors += 1,
        }
        if let Some(id) = entry.firmware_id {
            if let Some(firmware) = catalog.descriptor(id) {
                let digest = entry
                    .sha256
                    .map(|value| {
                        value
                            .iter()
                            .take(4)
                            .map(|byte| format!("{byte:02X}"))
                            .collect::<String>()
                    })
                    .unwrap_or_else(|| "--------".to_owned());
                lines.push(format!(
                    "{} · {} · {} bytes · SHA-256 {}… · {:?}",
                    firmware.name,
                    entry.path.display(),
                    entry.size_bytes,
                    digest,
                    entry.status
                ));
            }
        }
    }

    if lines.is_empty() {
        lines.push("Nenhum firmware conhecido foi identificado.".to_owned());
    }
    format!(
        "Identificados: {identified} · Duplicados: {duplicates} · Desconhecidos: {unknown} · Tamanho não suportado: {unsupported} · Erros: {errors}\n{}",
        lines.join("\n")
    )
}

/// Check the explicit V1 region compatibility matrix without inferring from a
/// broad market label. UNKNOWN/prototype/store-only identities stay unselectable.
fn supports_region(id: SmsFirmwareId, region: &str) -> bool {
    match id {
        SmsFirmwareId::JapanV21 => region == "japan",
        SmsFirmwareId::ExportUsEuV13
        | SmsFirmwareId::HangOnUsEuV34
        | SmsFirmwareId::MissileDefense3dUsEuV44 => matches!(region, "usa" | "europe"),
        SmsFirmwareId::AlexKiddUsEuBrazil1990 | SmsFirmwareId::HangOnSafariHuntUsEuBrazilV24 => {
            matches!(region, "brazil" | "usa" | "europe")
        }
        SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd => region == "korea",
        SmsFirmwareId::SonicEurope => region == "europe",
        SmsFirmwareId::EuropeV20RegionUnknown
        | SmsFirmwareId::PrototypeM404
        | SmsFirmwareId::PrototypeV10
        | SmsFirmwareId::StoreDisplayUnitUsa
        | SmsFirmwareId::Unclassified128KiBFirmwareVariant => false,
    }
}

/// Enforce the catalogued hardware variant, not a filename or user guess.
fn supports_console(console_variant: SmsFirmwareConsoleVariant, console: &str) -> bool {
    match console {
        "sms1" => matches!(
            console_variant,
            SmsFirmwareConsoleVariant::Sms1 | SmsFirmwareConsoleVariant::Sms1AndSms2
        ),
        "sms2" => matches!(
            console_variant,
            SmsFirmwareConsoleVariant::Sms2 | SmsFirmwareConsoleVariant::Sms1AndSms2
        ),
        "samsung" => console_variant == SmsFirmwareConsoleVariant::SamsungGamBoyIi,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{firmware_id_for_name, firmware_name_for_id, supports_region};
    use sun_sms_firmware::SmsFirmwareId;

    #[test]
    fn unknown_europe_v20_market_is_not_promoted_to_europe_selection() {
        assert!(!supports_region(
            SmsFirmwareId::EuropeV20RegionUnknown,
            "europe"
        ));
    }

    #[test]
    fn regional_selection_preserves_v1_supported_region_matrix() {
        assert!(supports_region(SmsFirmwareId::JapanV21, "japan"));
        assert!(!supports_region(SmsFirmwareId::JapanV21, "usa"));
        assert!(supports_region(
            SmsFirmwareId::HangOnSafariHuntUsEuBrazilV24,
            "brazil"
        ));
        assert!(!supports_region(SmsFirmwareId::HangOnUsEuV34, "brazil"));
        assert!(supports_region(SmsFirmwareId::SonicEurope, "europe"));
        assert!(supports_region(
            SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd,
            "korea"
        ));
    }

    #[test]
    fn descriptor_ids_round_trip_to_display_names() {
        let name = firmware_name_for_id("sms-japan-v2.1").unwrap();
        assert_eq!(name, "Master System Japan v2.1");
        assert_eq!(
            firmware_id_for_name(&name).as_deref(),
            Some("sms-japan-v2.1")
        );
    }
}
