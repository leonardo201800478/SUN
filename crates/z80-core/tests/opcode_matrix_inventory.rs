use std::collections::{HashMap, HashSet};

const OPCODE_MATRIX: &str = include_str!("../../../docs/z80/Z80_OPCODE_MATRIX_20261225.tsv");
const PREFIX_MATRIX: &str =
    include_str!("../../../docs/z80/Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv");

fn matrix_row(space: &str, opcode: &str) -> Vec<&'static str> {
    let prefix = format!("{space}\t{opcode}\t");
    let line = OPCODE_MATRIX
        .lines()
        .skip(1)
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("missing matrix row {space} {opcode}"));
    line.split('\t').collect()
}

#[test]
fn opcode_matrix_covers_all_seven_spaces_with_traceable_rows() {
    let expected = ["BASE", "CB", "ED", "DD", "FD", "DDCB", "FDCB"];
    let mut counts = HashMap::<&str, usize>::new();
    let mut implemented = HashMap::<&str, usize>::new();
    let mut keys = HashSet::new();
    let mut opcodes = HashMap::<&str, [bool; 256]>::new();

    for (line_number, line) in OPCODE_MATRIX.lines().enumerate().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(
            columns.len(),
            16,
            "matrix row {} has {} columns",
            line_number + 1,
            columns.len()
        );
        assert!(
            columns.iter().all(|column| !column.trim().is_empty()),
            "matrix row {} has an empty field",
            line_number + 1
        );

        let space = columns[0];
        let opcode = columns[1];
        if space == "ED" && columns[11] == "undefined" {
            assert_eq!(
                columns[14],
                "ed_reserved_opcodes_fail_closed_without_device_side_effects",
                "reserved ED row {} must point to the fail-closed regression",
                line_number + 1
            );
            assert_eq!(
                columns[15],
                "EXPECTED_UNSUPPORTED",
                "reserved ED row {} must be explicitly expected unsupported",
                line_number + 1
            );
        }
        assert!(expected.contains(&space), "unknown opcode space {space}");
        assert!(
            keys.insert((space, opcode)),
            "duplicate encoding {space} {opcode}"
        );

        let value = u8::from_str_radix(opcode.trim_start_matches("0x"), 16)
            .expect("opcode must be hexadecimal");
        let seen = opcodes.entry(space).or_insert([false; 256]);
        assert!(
            !seen[value as usize],
            "duplicate opcode value {space} {opcode}"
        );
        seen[value as usize] = true;

        *counts.entry(space).or_default() += 1;
        if columns[11] == "implemented" {
            *implemented.entry(space).or_default() += 1;
        }

        assert!(
            matches!(columns[10], "FACT" | "OBSERVATION" | "UNKNOWN"),
            "invalid evidence at row {}",
            line_number + 1
        );
        assert!(
            matches!(
                columns[11],
                "implemented"
                    | "partial-prefix"
                    | "missing"
                    | "missing-prefix"
                    | "missing-control"
                    | "undefined"
            ),
            "invalid V2 status at row {}",
            line_number + 1
        );
        assert!(
            matches!(
                columns[15],
                "PASS"
                    | "FAIL"
                    | "EXPECTED_UNSUPPORTED"
                    | "PENDING"
                    | "PREFIX_PENDING"
                    | "not-in-base-fixture"
            ),
            "invalid workload status at row {}",
            line_number + 1
        );
        assert_ne!(
            columns[12],
            "UNKNOWN",
            "V1 reference missing at row {}",
            line_number + 1
        );
        assert_ne!(
            columns[13],
            "UNKNOWN",
            "ZiLOG reference missing at row {}",
            line_number + 1
        );
    }

    assert_eq!(keys.len(), 7 * 256);
    for space in expected {
        assert_eq!(
            counts.get(space),
            Some(&256),
            "{space} must contain all 256 encodings"
        );
        assert!(
            opcodes
                .get(space)
                .expect("space must exist")
                .iter()
                .all(|seen| *seen),
            "{space} must cover every byte value"
        );
    }

    assert_eq!(implemented.get("CB"), Some(&256));
    assert_eq!(implemented.get("ED"), Some(&78));

    let ed_undefined = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| {
            let columns: Vec<_> = line.split('\t').collect();
            columns[0] == "ED" && columns[11] == "undefined"
        })
        .count();
    let ed_expected_unsupported = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| {
            let columns: Vec<_> = line.split('\t').collect();
            columns[0] == "ED" && columns[15] == "EXPECTED_UNSUPPORTED"
        })
        .count();
    assert_eq!(ed_undefined, 178);
    assert_eq!(ed_expected_unsupported, 178);
    assert_eq!(implemented.get("DD"), Some(&253));
    assert_eq!(implemented.get("FD"), Some(&253));
    assert_eq!(implemented.get("DDCB"), Some(&256));
    assert_eq!(implemented.get("FDCB"), Some(&256));

    let base_pass = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("PASS"))
        .count();
    let base_fail = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("FAIL"))
        .count();
    assert_eq!(base_pass, 253);
    assert_eq!(base_fail, 0);

    let base_prefix_pending = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| {
            line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("PREFIX_PENDING")
        })
        .count();
    let base_expected_unsupported = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| {
            line.starts_with("BASE\t") && line.split('\t').nth(15) == Some("EXPECTED_UNSUPPORTED")
        })
        .count();
    assert_eq!(base_prefix_pending, 2);
    assert_eq!(base_expected_unsupported, 1);
    let missing = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| {
            let columns: Vec<_> = line.split('\t').collect();
            matches!(columns[11], "missing" | "missing-prefix")
        })
        .count();
    assert_eq!(
        missing, 0,
        "all formerly missing DD/FD prefix routes are implemented"
    );
}

#[test]
fn opcode_matrix_records_documented_and_observed_edge_cases() {
    let halt = matrix_row("BASE", "0x76");
    assert_eq!(halt[11], "implemented");
    assert_eq!(halt[15], "PASS");
    assert_eq!(halt[6], "4");
    assert_eq!(halt[7], "1");

    let ex_sp_hl = matrix_row("BASE", "0xE3");
    assert_eq!(ex_sp_hl[2], "EX (SP),HL");
    assert_eq!(ex_sp_hl[6], "19");
    assert_eq!(ex_sp_hl[7], "5");
    assert_eq!(
        ex_sp_hl[8],
        "M1+RFSH;MEM_R(SP,3T);MEM_R(SP+1,4T);MEM_W(SP,3T);MEM_W(SP+1,5T)"
    );
    assert_eq!(ex_sp_hl[11], "implemented");
    assert_eq!(ex_sp_hl[15], "PASS");

    let sll = matrix_row("CB", "0x30");
    assert_eq!(sll[9], "undocumented");
    assert_eq!(sll[10], "OBSERVATION");
    assert_eq!(sll[11], "implemented");
    assert_eq!(sll[15], "PASS");
    let sll_hl = matrix_row("CB", "0x36");
    assert_eq!(sll_hl[11], "implemented");
    let bit_hl = matrix_row("CB", "0x46");
    assert_eq!(bit_hl[11], "implemented");
    assert_eq!(bit_hl[15], "PASS");
    let bit_hl_7 = matrix_row("CB", "0x7E");
    assert_eq!(bit_hl_7[11], "implemented");
    let rlc_hl = matrix_row("CB", "0x06");
    assert_eq!(rlc_hl[11], "implemented");
    assert_eq!(rlc_hl[6], "15");
    assert_eq!(rlc_hl[7], "4");
    let res_hl = matrix_row("CB", "0x86");
    assert_eq!(res_hl[11], "implemented");
    assert_eq!(res_hl[6], "15");
    assert_eq!(res_hl[7], "4");
    let set_hl = matrix_row("CB", "0xC6");
    assert_eq!(set_hl[11], "implemented");
    assert_eq!(set_hl[6], "15");
    assert_eq!(set_hl[7], "4");

    for opcode in ["0x00", "0x3F", "0x77", "0x7F", "0x80", "0xFF"] {
        let row = matrix_row("ED", opcode);
        assert_eq!(row[11], "undefined", "ED {opcode}");
        assert_eq!(
            row[14], "ed_reserved_opcodes_fail_closed_without_device_side_effects",
            "ED {opcode}"
        );
        assert_eq!(row[15], "EXPECTED_UNSUPPORTED", "ED {opcode}");
    }

    let in_b_c = matrix_row("ED", "0x40");
    assert_eq!(in_b_c[2], "IN B,(C)");
    assert_eq!(in_b_c[6], "12");
    assert_eq!(in_b_c[7], "3");
    assert_eq!(in_b_c[10], "OBSERVATION");
    assert_eq!(in_b_c[11], "implemented");
    assert_eq!(in_b_c[15], "PASS");

    let in_a_c = matrix_row("ED", "0x78");
    assert_eq!(in_a_c[2], "IN A,(C)");
    assert_eq!(in_a_c[11], "implemented");
    assert_eq!(in_a_c[15], "PASS");

    let ld_store_bc = matrix_row("ED", "0x43");
    assert_eq!(ld_store_bc[2], "LD (nn),BC");
    assert_eq!(ld_store_bc[6], "20");
    assert_eq!(ld_store_bc[7], "6");
    assert_eq!(ld_store_bc[8], "M1+RFSH;M1+RFSH;MEM_R;MEM_R;MEM_W;MEM_W");
    assert_eq!(ld_store_bc[10], "FACT");
    assert_eq!(ld_store_bc[11], "implemented");
    assert_eq!(ld_store_bc[15], "PASS");

    let ld_load_sp = matrix_row("ED", "0x7B");
    assert_eq!(ld_load_sp[2], "LD SP,(nn)");
    assert_eq!(ld_load_sp[6], "20");
    assert_eq!(ld_load_sp[7], "6");
    assert_eq!(ld_load_sp[11], "implemented");
    assert_eq!(ld_load_sp[15], "PASS");

    for (opcode, mnemonic) in [("0x67", "RRD"), ("0x6F", "RLD")] {
        let row = matrix_row("ED", opcode);
        assert_eq!(row[2], mnemonic);
        assert_eq!(row[6], "18");
        assert_eq!(row[7], "4");
        assert_eq!(row[8], "M1+RFSH;M1+RFSH;MEM_R;INTERNAL(4T);MEM_W");
        assert_eq!(row[10], "OBSERVATION");
        assert_eq!(row[11], "implemented");
        assert_eq!(row[15], "PASS");
    }

    let ld_i_a = matrix_row("ED", "0x47");
    assert_eq!(ld_i_a[2], "LD I,A");
    assert_eq!(ld_i_a[6], "9");
    assert_eq!(ld_i_a[7], "2");
    assert_eq!(ld_i_a[8], "M1+RFSH;M1+RFSH;INTERNAL");
    assert_eq!(ld_i_a[10], "FACT");
    assert_eq!(ld_i_a[11], "implemented");
    assert_eq!(ld_i_a[15], "PASS");

    let ld_r_a = matrix_row("ED", "0x4F");
    assert_eq!(ld_r_a[2], "LD R,A");
    assert_eq!(ld_r_a[6], "9");
    assert_eq!(ld_r_a[7], "2");
    assert_eq!(ld_r_a[11], "implemented");
    assert_eq!(ld_r_a[15], "PASS");

    for (opcode, mnemonic) in [("0x57", "LD A,I"), ("0x5F", "LD A,R")] {
        let row = matrix_row("ED", opcode);
        assert_eq!(row[2], mnemonic);
        assert_eq!(row[6], "9");
        assert_eq!(row[7], "2");
        assert_eq!(row[11], "implemented");
        assert_eq!(row[15], "PASS");
    }

    for (opcode, mnemonic) in [
        ("0x55", "RETN"),
        ("0x65", "RETN"),
        ("0x75", "RETN"),
        ("0x5D", "RETI"),
        ("0x6D", "RETI"),
        ("0x7D", "RETI"),
    ] {
        let row = matrix_row("ED", opcode);
        assert_eq!(row[2], mnemonic);
        assert_eq!(row[6], "14");
        assert_eq!(row[7], "4");
        assert_eq!(row[11], "implemented");
        assert_eq!(row[15], "PASS");
    }

    let neg_alias = matrix_row("ED", "0x4C");
    assert_eq!(neg_alias[2], "NEG");
    assert_eq!(neg_alias[6], "8");
    assert_eq!(neg_alias[7], "2");
    assert_eq!(neg_alias[10], "OBSERVATION");
    assert_eq!(neg_alias[11], "implemented");
    assert_eq!(neg_alias[15], "PASS");

    let im0_alias = matrix_row("ED", "0x6E");
    assert_eq!(im0_alias[2], "IM 0");
    assert_eq!(im0_alias[6], "8");
    assert_eq!(im0_alias[7], "2");
    assert_eq!(im0_alias[10], "OBSERVATION");
    assert_eq!(im0_alias[11], "implemented");
    assert_eq!(im0_alias[15], "PASS");

    let im1_alias = matrix_row("ED", "0x76");
    assert_eq!(im1_alias[2], "IM 1");
    assert_eq!(im1_alias[11], "implemented");
    assert_eq!(im1_alias[15], "PASS");

    let im2_alias = matrix_row("ED", "0x7E");
    assert_eq!(im2_alias[2], "IM 2");
    assert_eq!(im2_alias[11], "implemented");
    assert_eq!(im2_alias[15], "PASS");

    let in_c = matrix_row("ED", "0x70");
    assert_eq!(in_c[2], "IN (C)");
    assert_eq!(in_c[6], "12");
    assert_eq!(in_c[7], "3");
    assert_eq!(in_c[9], "undocumented");
    assert_eq!(in_c[10], "OBSERVATION");
    assert_eq!(in_c[11], "implemented");
    assert_eq!(
        in_c[14],
        "ed_in_c_discard_alias_covers_all_input_values_without_register_write"
    );
    assert_eq!(in_c[15], "PASS");

    let out_c_zero = matrix_row("ED", "0x71");
    assert_eq!(out_c_zero[2], "OUT (C),0");
    assert_eq!(out_c_zero[6], "12");
    assert_eq!(out_c_zero[7], "3");
    assert_eq!(out_c_zero[9], "undocumented");
    assert_eq!(out_c_zero[10], "OBSERVATION");
    assert_eq!(out_c_zero[11], "implemented");
    assert_eq!(
        out_c_zero[14],
        "ed_out_c_zero_alias_commits_zero_and_preserves_flags_with_wait"
    );
    assert_eq!(out_c_zero[15], "PASS");

    let indexed_half = matrix_row("DD", "0x66");
    assert_eq!(indexed_half[2], "LD H,(IX+d)");
    assert_eq!(indexed_half[6], "19");
    assert_eq!(indexed_half[7], "5");
    assert_eq!(indexed_half[11], "implemented");
    assert_eq!(
        indexed_half[14],
        "dd_fd_indexed_memory_e4a_covers_all_30_encodings_waits_wrap_and_replay"
    );

    for space in ["DD", "FD"] {
        for opcode in [
            "0x36", "0x46", "0x4E", "0x56", "0x5E", "0x66", "0x6E", "0x70", "0x71", "0x72", "0x73",
            "0x74", "0x75", "0x77", "0x7E",
        ] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "19", "{space} {opcode}");
            assert_eq!(row[7], "5", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14], "dd_fd_indexed_memory_e4a_covers_all_30_encodings_waits_wrap_and_replay",
                "{space} {opcode}"
            );
        }
    }

    for space in ["DD", "FD"] {
        for opcode in [
            "0x86", "0x8E", "0x96", "0x9E", "0xA6", "0xAE", "0xB6", "0xBE",
        ] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "19", "{space} {opcode}");
            assert_eq!(row[7], "5", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14], "dd_fd_indexed_alu_e4b_covers_all_16_encodings_waits_wrap_and_replay",
                "{space} {opcode}"
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
        }
    }

    for space in ["DD", "FD"] {
        for opcode in ["0x24", "0x25", "0x2C", "0x2D"] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "8", "{space} {opcode}");
            assert_eq!(row[7], "2", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14], "dd_fd_indexed_half_register_f028_inc_dec_covers_all_8_encodings",
                "{space} {opcode}"
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
        }
        for opcode in ["0x26", "0x2E"] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "11", "{space} {opcode}");
            assert_eq!(row[7], "3", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14],
                "dd_fd_indexed_half_register_f028_immediate_load_covers_all_4_encodings_with_wait_and_restore",
                "{space} {opcode}"
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
        }
    }

    for space in ["DD", "FD"] {
        for opcode in [
            "0x84", "0x85", "0x8C", "0x8D", "0x94", "0x95", "0x9C", "0x9D", "0xA4", "0xA5", "0xAC",
            "0xAD", "0xB4", "0xB5", "0xBC", "0xBD",
        ] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "8", "{space} {opcode}");
            assert_eq!(row[7], "2", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14], "dd_fd_indexed_half_register_alu_e4e_covers_all_32_encodings",
                "{space} {opcode}"
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
        }
    }

    for space in ["DD", "FD"] {
        for opcode in ["0x34", "0x35"] {
            let row = matrix_row(space, opcode);
            assert_eq!(row[6], "23", "{space} {opcode}");
            assert_eq!(row[7], "6", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[14], "dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay",
                "{space} {opcode}"
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
        }
    }

    for space in ["DDCB", "FDCB"] {
        for opcode in 0_u16..=255 {
            let opcode = format!("0x{opcode:02X}");
            let row = matrix_row(space, &opcode);
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert_eq!(
                row[6],
                if (u8::from_str_radix(&opcode[2..], 16).unwrap() >> 6) == 1 {
                    "20"
                } else {
                    "23"
                }
            );
            assert_eq!(
                row[7],
                if (u8::from_str_radix(&opcode[2..], 16).unwrap() >> 6) == 1 {
                    "5"
                } else {
                    "6"
                }
            );
            assert_eq!(row[15], "PASS", "{space} {opcode}");
            for test_name in [
                "dd_fd_indexed_cb_e5_executes_all_512_subopcodes_with_v2_flag_policy",
                "dd_fd_indexed_cb_e5_waits_snapshot_replay_and_prefix_replacement",
                "dd_fd_indexed_cb_e5_bit_is_read_only_and_signed_address_wraps",
            ] {
                assert!(
                    row[14].contains(test_name),
                    "{space} {opcode} is missing workload probe {test_name}"
                );
            }
        }
    }

    let ignored_exchange = matrix_row("DD", "0xEB");
    assert_eq!(ignored_exchange[2], "EX DE,HL");
    assert_eq!(ignored_exchange[9], "ignored-prefix-fallback");
    assert_eq!(ignored_exchange[11], "implemented");
    assert_eq!(ignored_exchange[8], "M1+RFSH;M1+RFSH");

    for (space, opcode) in [
        ("DD", "0x09"),
        ("DD", "0x19"),
        ("DD", "0x21"),
        ("DD", "0x23"),
        ("DD", "0x29"),
        ("DD", "0x2B"),
        ("DD", "0x39"),
        ("DD", "0xE9"),
        ("DD", "0xF9"),
        ("FD", "0x09"),
        ("FD", "0x19"),
        ("FD", "0x21"),
        ("FD", "0x23"),
        ("FD", "0x29"),
        ("FD", "0x2B"),
        ("FD", "0x39"),
        ("FD", "0xE9"),
        ("FD", "0xF9"),
    ] {
        assert_eq!(
            matrix_row(space, opcode)[11],
            "implemented",
            "{space} {opcode}"
        );
    }
    for (space, opcode) in [
        ("DD", "0x22"),
        ("DD", "0x2A"),
        ("DD", "0xE1"),
        ("DD", "0xE3"),
        ("DD", "0xE5"),
        ("FD", "0x22"),
        ("FD", "0x2A"),
        ("FD", "0xE1"),
        ("FD", "0xE3"),
        ("FD", "0xE5"),
    ] {
        assert_eq!(
            matrix_row(space, opcode)[11],
            "implemented",
            "{space} {opcode}"
        );
    }

    let indexed_bit = matrix_row("DDCB", "0x46");
    assert_eq!(indexed_bit[2], "BIT 0,(IX+d)");
    assert_eq!(indexed_bit[6], "20");
    assert_eq!(indexed_bit[7], "5");
    assert!(indexed_bit[5].contains("UNKNOWN(preserved)"));

    let indexed_res = matrix_row("FDCB", "0x86");
    assert_eq!(indexed_res[2], "RES 0,(IY+d)");
    assert_eq!(indexed_res[6], "23");
    assert_eq!(indexed_res[7], "6");
}

#[test]
fn repeated_prefix_matrix_records_precedence_and_exceptions() {
    let mut sequences = HashSet::new();
    let mut rows = 0usize;
    for (line_number, line) in PREFIX_MATRIX.lines().enumerate().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(
            columns.len(),
            12,
            "prefix row {} has invalid column count",
            line_number + 1
        );
        assert!(
            columns.iter().all(|column| !column.trim().is_empty()),
            "prefix row {} has an empty field",
            line_number + 1
        );
        assert!(
            sequences.insert(columns[0]),
            "duplicate prefix sequence {}",
            columns[0]
        );
        assert!(matches!(columns[6], "FACT" | "OBSERVATION" | "UNKNOWN"));
        let sequence_parts: Vec<_> = columns[0].split_whitespace().collect();
        let is_e4a_sequence = sequence_parts.len() == 3
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(
                sequence_parts[1],
                "36" | "46"
                    | "4E"
                    | "56"
                    | "5E"
                    | "66"
                    | "6E"
                    | "70"
                    | "71"
                    | "72"
                    | "73"
                    | "74"
                    | "75"
                    | "77"
                    | "7E"
            )
            && sequence_parts[2] == "d";
        let is_e4b_sequence = sequence_parts.len() == 3
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(
                sequence_parts[1],
                "86" | "8E" | "96" | "9E" | "A6" | "AE" | "B6" | "BE"
            )
            && sequence_parts[2] == "d";
        let is_e4b_repeated_sequence = sequence_parts.len() == 4
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(sequence_parts[1], "DD" | "FD")
            && matches!(
                sequence_parts[2],
                "86" | "8E" | "96" | "9E" | "A6" | "AE" | "B6" | "BE"
            )
            && sequence_parts[3] == "d";
        let is_f028_repeated_sequence = (sequence_parts.len() == 3
            && sequence_parts[..2]
                .iter()
                .all(|part| matches!(*part, "DD" | "FD"))
            && matches!(sequence_parts[2], "24" | "25" | "2C" | "2D"))
            || (sequence_parts.len() == 4
                && sequence_parts[..2]
                    .iter()
                    .all(|part| matches!(*part, "DD" | "FD"))
                && matches!(sequence_parts[2], "26" | "2E")
                && sequence_parts[3] == "n");
        let is_e4e_repeated_sequence = sequence_parts.len() == 3
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(sequence_parts[1], "DD" | "FD")
            && matches!(
                sequence_parts[2],
                "84" | "85"
                    | "8C"
                    | "8D"
                    | "94"
                    | "95"
                    | "9C"
                    | "9D"
                    | "A4"
                    | "A5"
                    | "AC"
                    | "AD"
                    | "B4"
                    | "B5"
                    | "BC"
                    | "BD"
            );
        let is_e4d_repeated_sequence = sequence_parts.len() == 3
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(sequence_parts[1], "DD" | "FD")
            && matches!(
                sequence_parts[2],
                "44" | "45"
                    | "4C"
                    | "4D"
                    | "54"
                    | "55"
                    | "5C"
                    | "5D"
                    | "60"
                    | "61"
                    | "62"
                    | "63"
                    | "64"
                    | "65"
                    | "67"
                    | "68"
                    | "69"
                    | "6A"
                    | "6B"
                    | "6C"
                    | "6D"
                    | "6F"
                    | "7C"
                    | "7D"
            );
        let is_e4c_sequence = sequence_parts.len() == 3
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(sequence_parts[1], "34" | "35")
            && sequence_parts[2] == "d";
        let is_e4c_repeated_sequence = matches!(sequence_parts.len(), 4 | 5)
            && sequence_parts[..sequence_parts.len() - 2]
                .iter()
                .all(|part| matches!(*part, "DD" | "FD"))
            && matches!(sequence_parts[sequence_parts.len() - 2], "34" | "35")
            && sequence_parts[sequence_parts.len() - 1] == "d";
        let is_e5_sequence = sequence_parts.len() == 4
            && matches!(sequence_parts[0], "DD" | "FD")
            && sequence_parts[1] == "CB"
            && sequence_parts[2] == "d";
        let is_e5_repeated_sequence = sequence_parts.len() == 5
            && matches!(sequence_parts[0], "DD" | "FD")
            && matches!(sequence_parts[1], "DD" | "FD")
            && sequence_parts[2] == "CB"
            && sequence_parts[3] == "d";
        // IM0 supplies the leading FD byte through INTACK; the remaining
        // indexed-CB bytes are fetched from memory by the normal decoder.
        let is_im0_injected_e5_sequence = sequence_parts.len() == 5
            && sequence_parts[0] == "IM0:"
            && sequence_parts[1] == "FD"
            && sequence_parts[2] == "CB"
            && sequence_parts[3] == "d"
            && sequence_parts[4] == "00";
        let expected_status = match columns[0] {
            "DD DD 21 nn nn" | "DD FD 21 nn nn" | "FD DD 21 nn nn" | "FD FD 21 nn nn"
            | "DD ED 44" | "FD ED 4D" | "DD EB" | "FD EB" | "DD 76" | "FD 76" | "DD DD 00"
            | "FD DD 00" | "DD 22" | "FD 22" | "DD 2A" | "FD 2A" | "DD E1" | "FD E1" | "DD E3"
            | "FD E3" | "DD E5" | "FD E5" => "implemented",
            _ if is_e4a_sequence
                || is_e4b_sequence
                || is_e4b_repeated_sequence
                || is_e4d_repeated_sequence
                || is_e4e_repeated_sequence
                || is_f028_repeated_sequence
                || is_e4c_sequence
                || is_e4c_repeated_sequence
                || is_e5_sequence
                || is_e5_repeated_sequence
                || is_im0_injected_e5_sequence =>
            {
                "implemented"
            }
            _ => "missing",
        };
        assert_eq!(
            columns[7], expected_status,
            "prefix sequence {}",
            columns[0]
        );

        let (expected_test, expected_validation) = match columns[0] {
            "DD DD 21 nn nn" | "DD FD 21 nn nn" | "FD DD 21 nn nn" | "FD FD 21 nn nn" => (
                "repeated_index_prefix_operand_regressions_select_the_last_prefix_and_keep_all_tstates",
                "VALIDATED",
            ),
            "DD ED 44" | "FD ED 4D" => (
                "dd_fd_ed_fallback_regressions_reach_the_ed_decoder",
                "VALIDATED",
            ),
            "DD EB" | "FD EB" => (
                "dd_fd_ignored_ex_de_hl_regressions_keep_base_semantics",
                "VALIDATED",
            ),
            "DD 76" | "FD 76" => (
                "dd_fd_prefixed_halt_regressions_enter_halt_after_the_prefix",
                "VALIDATED",
            ),
            "DD DD 00" | "FD DD 00" => (
                "repeated_index_prefix_nop_fallback_regressions_retain_prefix_overhead",
                "VALIDATED",
            ),
            _ => ("", "VALIDATED"),
        };
        if !expected_test.is_empty() {
            assert_eq!(
                columns[10], expected_test,
                "traceability for {}",
                columns[0]
            );
        }
        assert_eq!(
            columns[11], expected_validation,
            "validation state for {}",
            columns[0]
        );
        rows += 1;
    }

    assert_eq!(
        rows, 92,
        "prefix matrix must retain all 92 classified sequences"
    );
    assert_eq!(
        PREFIX_MATRIX
            .lines()
            .skip(1)
            .filter(|line| line.split('\t').nth(11) == Some("PENDING"))
            .count(),
        0,
        "no classified prefix sequence may remain pending after this closeout"
    );
    for required in [
        "DD FD 21 nn nn",
        "FD DD 21 nn nn",
        "DD 22",
        "FD 22",
        "DD 2A",
        "FD 2A",
        "DD E1",
        "FD E1",
        "DD E3",
        "FD E3",
        "DD E5",
        "FD E5",
        "DD ED 44",
        "DD CB d 00",
        "FD CB d 00",
        "IM0: FD CB d 00",
        "DD DD CB d 00",
        "DD FD CB d 00",
        "FD DD CB d 00",
        "DD EB",
        "DD 36 d",
        "FD 7E d",
        "DD 66 d",
        "DD 74 d",
        "FD 6E d",
        "FD 75 d",
        "DD 86 d",
        "FD BE d",
        "DD DD 86 d",
        "FD FD BE d",
        "DD FD 8E d",
        "FD DD 9E d",
        "DD 34 d",
        "FD 35 d",
        "DD DD 34 d",
        "FD FD 35 d",
        "DD FD 34 d",
        "FD DD 35 d",
        "DD FD DD 34 d",
        "FD DD FD 35 d",
    ] {
        assert!(
            sequences.contains(required),
            "missing prefix case {required}"
        );
    }
}

#[test]
fn e4d_register_only_half_register_ld_rows_are_implemented_and_traceable() {
    let opcodes = [
        "0x44", "0x45", "0x4C", "0x4D", "0x54", "0x55", "0x5C", "0x5D", "0x60", "0x61", "0x62",
        "0x63", "0x64", "0x65", "0x67", "0x68", "0x69", "0x6A", "0x6B", "0x6C", "0x6D", "0x6F",
        "0x7C", "0x7D",
    ];
    for space in ["DD", "FD"] {
        for opcode in opcodes {
            let row = matrix_row(space, opcode);
            assert_eq!(row[9], "index-substitution", "{space} {opcode}");
            assert_eq!(row[10], "OBSERVATION", "{space} {opcode}");
            assert_eq!(row[11], "implemented", "{space} {opcode}");
            assert!(row[14].contains(
                "dd_fd_indexed_half_register_ld_e4d_covers_all_48_register_only_encodings"
            ));
        }
    }
}

#[test]
fn dd_fd_prefix_dispatch_and_fallback_matrix_are_traceable() {
    let dd_prefix = matrix_row("BASE", "0xDD");
    let fd_prefix = matrix_row("BASE", "0xFD");
    let ed_prefix = matrix_row("BASE", "0xED");
    assert_eq!(dd_prefix[11], "partial-prefix");
    assert_eq!(fd_prefix[11], "partial-prefix");
    assert_eq!(dd_prefix[15], "PREFIX_PENDING");
    assert_eq!(fd_prefix[15], "PREFIX_PENDING");
    assert_eq!(ed_prefix[11], "partial-prefix");
    assert_eq!(ed_prefix[15], "EXPECTED_UNSUPPORTED");

    let ddcb = matrix_row("DD", "0xCB");
    let fdcb = matrix_row("FD", "0xCB");
    for row in [ddcb, fdcb] {
        assert_eq!(row[11], "implemented");
        assert_eq!(row[15], "not-in-base-fixture");
        assert!(
            row[14].contains("dd_fd_indexed_cb_e5_executes_all_512_subopcodes_with_v2_flag_policy")
        );
    }

    for space in ["DD", "FD"] {
        let fallback_count = OPCODE_MATRIX
            .lines()
            .skip(1)
            .filter(|line| {
                let columns: Vec<_> = line.split('\t').collect();
                columns[0] == space
                    && columns[14]
                        == "dd_fd_base_fallback_matrix_matches_base_semantics_with_one_prefix_m1"
            })
            .count();
        assert_eq!(fallback_count, 165, "{space} generic BASE fallback rows");

        let halt = matrix_row(space, "0x76");
        assert_eq!(
            halt[14],
            "dd_fd_prefixed_halt_regressions_enter_halt_after_the_prefix"
        );
        let ex_de_hl = matrix_row(space, "0xEB");
        assert_eq!(
            ex_de_hl[14],
            "dd_fd_ignored_ex_de_hl_regressions_keep_base_semantics"
        );
    }

    let failed_workload_probes = OPCODE_MATRIX
        .lines()
        .skip(1)
        .filter(|line| line.split('\t').nth(15) == Some("FAIL"))
        .count();
    assert_eq!(failed_workload_probes, 0);
}
