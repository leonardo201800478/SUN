//! RetroAchievements integration crate for SUN V2.
//!
//! Provides:
//! - RFC 1321 MD5 hashing with official Sega Master System 512-byte header strip.
//! - OS-native encrypted credential storage (Windows DPAPI; passwords never saved).
//! - RetroAchievements Web API (`dorequest.php`) client for login, game lookup,
//!   patch/unlocks download, session start, and achievement awards.
//! - Allocation-free per-frame `MemAddr` condition evaluator for SMS 8 KiB RAM.

pub mod api;
pub mod credentials;
pub mod evaluator;
pub mod md5;

pub use api::{
    RaAchievementDef, RaGameInfo, RaLoginResult, award_achievement, load_game_data,
    login_with_password, login_with_token, lookup_game_id,
};
pub use credentials::{
    RaCredentials, clear_credentials, default_credentials_path, load_credentials, save_credentials,
};
pub use evaluator::{RaRuntimeEvaluator, RaTriggeredAchievement};
pub use md5::{md5_bytes, md5_hex, sms_rom_md5_hex};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc1321_test_vectors_and_strips_sms_512b_header() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );

        let rom = vec![0x42u8; 32 * 1024];
        let mut headered = vec![0xAAu8; 512];
        headered.extend_from_slice(&rom);
        assert_eq!(sms_rom_md5_hex(&rom), sms_rom_md5_hex(&headered));
    }

    #[test]
    fn dpapi_credentials_encrypt_decrypt_roundtrip_without_plaintext_leak() {
        let dir = std::env::temp_dir().join("sun_ra_dpapi_test");
        let path = dir.join("creds.bin");
        let creds = RaCredentials {
            username: "sun_tester".to_owned(),
            token: "SECRET_TOKEN_987654321".to_owned(),
        };
        save_credentials(&path, &creds).unwrap();
        let raw = std::fs::read(&path).unwrap();
        let raw_lossy = String::from_utf8_lossy(&raw);
        assert!(
            !raw_lossy.contains("SECRET_TOKEN_987654321"),
            "token must never appear in plaintext on disk"
        );
        let loaded = load_credentials(&path).unwrap().unwrap();
        assert_eq!(loaded, creds);
        clear_credentials(&path).unwrap();
        assert_eq!(load_credentials(&path).unwrap(), None);
    }

    #[test]
    fn evaluator_detects_delta_transition_bit_flag_and_hit_count() {
        let defs = vec![
            RaAchievementDef {
                id: 101,
                title: "Primeira Moeda".to_owned(),
                description: "Coletar 1 moeda".to_owned(),
                points: 5,
                // Byte at 0x0010 transitions from 0 -> 1
                mem_addr: "d0xH0010=0_0xH0010=1".to_owned(),
                badge_name: String::new(),
                flags: 3,
                unlocked_softcore: false,
                unlocked_hardcore: false,
            },
            RaAchievementDef {
                id: 102,
                title: "Chefe Derrotado".to_owned(),
                description: "Bit 2 ligado por 2 frames".to_owned(),
                points: 10,
                mem_addr: "0xO0020=1(2)".to_owned(),
                badge_name: String::new(),
                flags: 3,
                unlocked_softcore: false,
                unlocked_hardcore: false,
            },
        ];

        let mut eval = RaRuntimeEvaluator::load(&defs, true);
        let mut ram = [0u8; 8192];
        let mut triggered = Vec::new();

        // Frame 0: seed delta/prior
        eval.evaluate_frame(&ram, &mut triggered);
        assert!(triggered.is_empty());

        // Frame 1: coin 0 -> 1 triggers 101; bit 2 = 1 (1/2 hits for 102)
        ram[0x0010] = 1;
        ram[0x0020] = 0x04;
        eval.evaluate_frame(&ram, &mut triggered);
        assert_eq!(triggered.len(), 1);
        assert_eq!(triggered[0].id, 101);

        // Frame 2: bit 2 = 1 (2/2 hits -> triggers 102; 101 does not retrigger)
        eval.evaluate_frame(&ram, &mut triggered);
        assert_eq!(triggered.len(), 1);
        assert_eq!(triggered[0].id, 102);

        // Frame 3: nothing left
        eval.evaluate_frame(&ram, &mut triggered);
        assert!(triggered.is_empty());
        assert_eq!(eval.active_count(), 0);
    }
}
