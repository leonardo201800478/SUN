//! SMS firmware manager presentation helpers.
//!
//! This module adapts the region/model selection policy to the V2 catalog.
//! It filters identities found by the host-side scanner and resolves the exact
//! selected descriptor/path into a worker boot configuration. The backend
//! independently re-reads and validates firmware bytes before machine creation.

use crate::backend::SmsDesktopBootMode;
use std::path::{Path, PathBuf};
use sun_sms_firmware::{
    SmsFirmwareCatalog, SmsFirmwareConsoleVariant, SmsFirmwareId, SmsFirmwareMapping,
    SmsFirmwareModel, SmsFirmwareScanEntry, SmsFirmwareScanStatus,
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

/// Resolve a persisted descriptor and exact scanned path into a runtime boot selection.
/// The backend re-reads and validates the file again immediately before machine creation.
pub fn resolve_selected_firmware_boot_mode(
    descriptor_id: &str,
    selected_path: &str,
    entries: &[SmsFirmwareScanEntry],
) -> Result<SmsDesktopBootMode, String> {
    let catalog = SmsFirmwareCatalog::sms_default();
    let entry = catalog
        .entries()
        .iter()
        .find(|entry| entry.descriptor.id() == descriptor_id)
        .ok_or_else(|| {
            format!("Identificador de firmware não existe no catálogo: {descriptor_id}")
        })?;
    if entry.descriptor.model() != SmsFirmwareModel::MasterSystem
        || entry.mapping == SmsFirmwareMapping::Unresolved
    {
        return Err(format!(
            "Firmware {descriptor_id} não possui mapeamento Master System suportado para boot."
        ));
    }
    let path = Path::new(selected_path);
    let scanned = entries.iter().any(|scan| {
        scan.status == SmsFirmwareScanStatus::Identified
            && scan.firmware_id == Some(entry.id)
            && scan.path == path
    });
    if !scanned {
        return Err(
            "Firmware selecionado não corresponde mais ao scan atual; execute novo scan."
                .to_owned(),
        );
    }
    Ok(SmsDesktopBootMode::SelectedFirmware {
        id: entry.id,
        path: PathBuf::from(path),
    })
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
        if let Some(id) = entry.firmware_id
            && let Some(firmware) = catalog.descriptor(id)
        {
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
                "{} · {} · {} bytes · SHA-256 {}… · scan {:?} · boot evidence {:?}",
                firmware.name,
                entry.path.display(),
                entry.size_bytes,
                digest,
                entry.status,
                firmware.boot_evidence
            ));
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
    fn selected_firmware_requires_a_current_identified_scan_entry() {
        use super::resolve_selected_firmware_boot_mode;
        use std::path::PathBuf;
        use sun_sms_firmware::{
            SmsFirmwareCatalog, SmsFirmwareId, SmsFirmwareScanEntry, SmsFirmwareScanStatus,
        };

        let path = PathBuf::from("C:/BIOS/japan.sms");
        assert!(
            resolve_selected_firmware_boot_mode("sms-japan-v2.1", path.to_str().unwrap(), &[])
                .is_err()
        );
        let entries = [SmsFirmwareScanEntry {
            path: path.clone(),
            size_bytes: 8192,
            sha256: None,
            firmware_id: Some(SmsFirmwareId::JapanV21),
            status: SmsFirmwareScanStatus::Identified,
        }];
        let selected =
            resolve_selected_firmware_boot_mode("sms-japan-v2.1", path.to_str().unwrap(), &entries)
                .unwrap();
        assert_eq!(
            selected,
            crate::backend::SmsDesktopBootMode::SelectedFirmware {
                id: SmsFirmwareId::JapanV21,
                path,
            }
        );

        let catalog = SmsFirmwareCatalog::sms_default();
        let alex_kidd_id = catalog
            .descriptor(SmsFirmwareId::AlexKiddUsEuBrazil1990)
            .unwrap()
            .descriptor
            .id();
        let alex_kidd_path = PathBuf::from("C:/BIOS/alex-kidd.sms");
        let alex_kidd_entries = [SmsFirmwareScanEntry {
            path: alex_kidd_path.clone(),
            size_bytes: 128 * 1024,
            sha256: None,
            firmware_id: Some(SmsFirmwareId::AlexKiddUsEuBrazil1990),
            status: SmsFirmwareScanStatus::Identified,
        }];
        assert_eq!(
            resolve_selected_firmware_boot_mode(
                alex_kidd_id,
                alex_kidd_path.to_str().unwrap(),
                &alex_kidd_entries,
            )
            .unwrap(),
            crate::backend::SmsDesktopBootMode::SelectedFirmware {
                id: SmsFirmwareId::AlexKiddUsEuBrazil1990,
                path: alex_kidd_path,
            }
        );

        let store_id = catalog
            .descriptor(SmsFirmwareId::StoreDisplayUnitUsa)
            .unwrap()
            .descriptor
            .id();
        let store_path = PathBuf::from("C:/BIOS/store.sms");
        let store_entries = [SmsFirmwareScanEntry {
            path: store_path.clone(),
            size_bytes: 16 * 1024,
            sha256: None,
            firmware_id: Some(SmsFirmwareId::StoreDisplayUnitUsa),
            status: SmsFirmwareScanStatus::Identified,
        }];
        assert!(
            resolve_selected_firmware_boot_mode(
                store_id,
                store_path.to_str().unwrap(),
                &store_entries,
            )
            .is_err(),
            "StoreDisplayUnit / unresolved mapping firmware must remain blocked"
        );
    }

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
