use std::collections::{HashMap, HashSet};

const OPCODE_MATRIX: &str = include_str!("../../../docs/z80/Z80_OPCODE_MATRIX_20261225.tsv");
const PREFIX_MATRIX: &str = include_str!("../../../docs/z80/Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv");

#[test]
fn opcode_matrix_covers_all_seven_spaces_with_traceable_rows() {
    let expected = ["BASE", "CB", "ED", "DD", "FD", "DDCB", "FDCB"];
    let mut counts = HashMap::<&str, usize>::new();
    let mut implemented = HashMap::<&str, usize>::new();
    let mut keys = HashSet::new();
    let mut opcodes = HashMap::<&str, [bool; 256]>::new();

    for (line_number, line) in OPCODE_MATRIX.lines().enumerate().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(columns.len(), 16, "matrix row {} has {} columns", line_number + 1, columns.len());
        assert!(columns.iter().all(|column| !column.trim().is_empty()), "matrix row {} has an empty field", line_number + 1);

        let space = columns[0];
        let opcode = columns[1];
        assert!(expected.contains(&space), "unknown opcode space {space}");
        assert!(keys.insert((space, opcode)), "duplicate encoding {space} {opcode}");
        let value = u8::from_str_radix(opcode.trim_start_matches("0x"), 16).expect("opcode must be hexadecimal");
        let seen = opcodes.entry(space).or_insert([false; 256]);
        assert!(!seen[value as usize], "duplicate opcode value {space} {opcode}");
        seen[value as usize] = true;
        *counts.entry(space).or_default() += 1;
        if columns[11] == "implemented" {
            *implemented.entry(space).or_default() += 1;
        }

        assert!(matches!(columns[10], "FACT" | "OBSERVATION" | "UNKNOWN"), "invalid evidence at row {}", line_number + 1);
        assert!(matches!(
            columns[11],
            "implemented" | "partial-prefix" | "missing" | "missing-prefix" | "missing-control" | "undefined"
        ), "invalid V2 status at row {}", line_number + 1);
        assert!(matches!(columns[15], "PASS" | "FAIL" | "not-in-base-fixture"), "invalid workload status at row {}", line_number + 1);
        assert_ne!(columns[12], "UNKNOWN", "V1 reference missing at row {}", line_number + 1);
        assert_ne!(columns[13], "UNKNOWN", "ZiLOG reference missing at row {}", line_number + 1);
    }

    assert_eq!(keys.len(), 7 * 256);
    for space in expected {
        assert_eq!(counts.get(space), Some(&256), "{space} must contain all 256 encodings");
        assert!(opcodes.get(space).expect("space must exist").iter().all(|seen| *seen), "{space} must cover every byte value");
    }
    assert_eq!(implemented.get("DD").copied().unwrap_or(0), 0);
    assert_eq!(implemented.get("FD").copied().unwrap_or(0), 0);
    assert_eq!(implemented.get("DDCB").copied().unwrap_or(0), 0);
    assert_eq!(implemented.get("FDCB").copied().unwrap_or(0), 0);
    assert_eq!(implemented.get("CB"), Some(&217));
    assert_eq!(implemented.get("ED"), Some(&21));

    let base_pass = OPCODE_MATRIX.lines().skip(1)
        .filter(|line| line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("PASS"))
        .count();
    let base_fail = OPCODE_MATRIX.lines().skip(1)
        .filter(|line| line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("FAIL"))
        .count();
    assert_eq!(base_pass, 251);
    assert_eq!(base_fail, 5);
}

#[test]
fn repeated_prefix_matrix_records_precedence_and_exceptions() {
    let mut sequences = HashSet::new();
    let mut rows = 0usize;
    for (line_number, line) in PREFIX_MATRIX.lines().enumerate().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(columns.len(), 11, "prefix row {} has invalid column count", line_number + 1);
        assert!(columns.iter().all(|column| !column.trim().is_empty()), "prefix row {} has an empty field", line_number + 1);
        assert!(sequences.insert(columns[0]), "duplicate prefix sequence {}", columns[0]);
        assert!(matches!(columns[6], "FACT" | "OBSERVATION" | "UNKNOWN"));
        assert_eq!(columns[7], "missing", "current V2 has no DD/FD prefix decoder");
        rows += 1;
    }
    assert!(rows >= 16, "prefix matrix must include repeated-prefix and exception cases");
    for required in ["DD FD 21 nn nn", "FD DD 21 nn nn", "DD ED 44", "DD CB d 00", "DD EB", "DD 66 d", "DD 74 d"] {
        assert!(sequences.contains(required), "missing prefix case {required}");
    }
}
