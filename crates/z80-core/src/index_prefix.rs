//! DD/FD opcode classification shared by the resumable Z80 prefix decoder.
//!
//! This module classifies whether an opcode substitutes HL/H/L/(HL) with IX/IY
//! forms. It does not implement indexed instruction execution or DDCB/FDCB.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IndexOpcodeClass {
    UsesIndex,
    Ignored,
    IndexedCb,
}

/// Classify the terminal opcode after a DD/FD prefix.
///
/// UsesIndex routes the terminal byte to the DD/FD executor; any member not
/// implemented there remains fail-closed. Ignored permits the existing BASE
/// decoder to run without refetching the already sampled opcode byte.
pub(crate) const fn classify_index_opcode(opcode: u8) -> IndexOpcodeClass {
    if opcode == 0xCB {
        return IndexOpcodeClass::IndexedCb;
    }

    if matches!(
        opcode,
        0x09 | 0x19
            | 0x21
            | 0x22
            | 0x23
            | 0x29
            | 0x2A
            | 0x2B
            | 0x39
            | 0xE1
            | 0xE3
            | 0xE5
            | 0xE9
            | 0xF9
            | 0x24
            | 0x25
            | 0x26
            | 0x2C
            | 0x2D
            | 0x2E
            | 0x34
            | 0x35
            | 0x36
    ) {
        return IndexOpcodeClass::UsesIndex;
    }

    if opcode >= 0x40 && opcode <= 0x7F && opcode != 0x76 {
        let destination = (opcode >> 3) & 0x07;
        let source = opcode & 0x07;
        if matches!(destination, 4..=6) || matches!(source, 4..=6) {
            return IndexOpcodeClass::UsesIndex;
        }
    }

    if opcode >= 0x80 && opcode <= 0xBF && matches!(opcode & 0x07, 4..=6) {
        return IndexOpcodeClass::UsesIndex;
    }

    IndexOpcodeClass::Ignored
}

#[cfg(test)]
mod tests {
    use super::{IndexOpcodeClass, classify_index_opcode};

    #[test]
    fn classifies_index_register_and_indexed_memory_families() {
        for opcode in [
            0x09, 0x19, 0x21, 0x22, 0x23, 0x29, 0x2A, 0x2B, 0x39, 0xE1, 0xE3, 0xE5, 0xE9, 0xF9,
            0x24, 0x25, 0x26, 0x2C, 0x2D, 0x2E, 0x34, 0x35, 0x36, 0x46, 0x4E, 0x56, 0x5E, 0x66,
            0x6E, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, 0x7E, 0x86, 0x8E, 0x96, 0x9E, 0xA6,
            0xAE, 0xB6, 0xBE, 0x84, 0x85, 0x8C, 0x8D, 0x94, 0x95, 0x9C, 0x9D, 0xA4,
            0xA5, 0xAC, 0xAD, 0xB4, 0xB5, 0xBC, 0xBD,
        ] {
            assert_eq!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::UsesIndex,
                "{opcode:02X}"
            );
        }
    }

    #[test]
    fn preserves_documented_ignored_prefix_exceptions() {
        for opcode in [0x00, 0x08, 0x10, 0x18, 0x76, 0xC3, 0xC5, 0xEB, 0xF3, 0xFB] {
            assert_eq!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::Ignored,
                "{opcode:02X}"
            );
        }
    }

    #[test]
    fn routes_cb_to_the_separate_indexed_cb_family() {
        assert_eq!(classify_index_opcode(0xCB), IndexOpcodeClass::IndexedCb);
    }

    #[test]
    fn every_opcode_has_one_deterministic_classification() {
        for opcode in 0_u8..=u8::MAX {
            assert!(matches!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::UsesIndex
                    | IndexOpcodeClass::Ignored
                    | IndexOpcodeClass::IndexedCb
            ));
        }
    }
}
