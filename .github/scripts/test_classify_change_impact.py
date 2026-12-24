#!/usr/bin/env python3
"""Unit tests for the fail-closed SUN V2 path classifier."""

import unittest

from classify_change_impact import classify_paths


class ChangeImpactClassificationTests(unittest.TestCase):
    def test_markdown_and_docs_text_only_are_docs_only(self):
        result = classify_paths([
            "README.md",
            "ROADMAP.md",
            "docs/research/notes.txt",
            "docs/architecture/design.rst",
            "docs/ui/example.mdx",
        ])
        self.assertEqual(result, {
            "docs_only": True,
            "ci_only": False,
            "rust_workspace": False,
            "z80_core": False,
            "vdp_core": False,
            "psg_core": False,
            "fm_core": False,
            "sms_integration": False,
            "sms_firmware": False,
        })

    def test_ci_control_plane_only_does_not_require_rust_workspace(self):
        result = classify_paths([
            ".github/workflows/ci.yml",
            ".github/actions/setup-rust/action.yml",
            ".github/scripts/classify_change_impact.py",
            ".actionlint.yaml",
        ])
        self.assertEqual(result, {
            "docs_only": False,
            "ci_only": True,
            "rust_workspace": False,
            "z80_core": False,
            "vdp_core": False,
            "psg_core": False,
            "fm_core": False,
            "sms_integration": False,
            "sms_firmware": False,
        })

    def test_docs_mixed_with_ci_remains_non_rust(self):
        result = classify_paths([
            "README.md",
            ".github/workflows/ci.yml",
        ])
        self.assertFalse(result["docs_only"])
        self.assertTrue(result["ci_only"])
        self.assertFalse(result["rust_workspace"])

    def test_mixed_documentation_and_component_requires_workspace_and_targeted_validation(self):
        result = classify_paths([
            "README.md",
            "crates/z80-core/src/lib.rs",
        ])
        self.assertTrue(result["rust_workspace"])
        self.assertTrue(result["z80_core"])

    def test_unclassified_json_requires_workspace(self):
        result = classify_paths(["config/hardware-profiles.json"])
        self.assertTrue(result["rust_workspace"])

    def test_plain_text_outside_docs_requires_workspace(self):
        result = classify_paths(["verification/expected-output.txt"])
        self.assertTrue(result["rust_workspace"])

    def test_extensionless_or_unknown_path_requires_workspace(self):
        for path in ("LICENSE", ".cargo/config", "tools/data.bin", ".github/unknown/file"):
            with self.subTest(path=path):
                result = classify_paths([path])
                self.assertTrue(result["rust_workspace"])
                self.assertFalse(result["docs_only"])
                self.assertFalse(result["ci_only"])

    def test_suffix_matching_is_case_insensitive(self):
        result = classify_paths(["docs/ADR/Decision.MD"])
        self.assertTrue(result["docs_only"])

    def test_path_with_trailing_space_is_not_silently_normalized(self):
        result = classify_paths(["README.md "])
        self.assertFalse(result["docs_only"])
        self.assertTrue(result["rust_workspace"])

    def test_isolated_sms_components_run_targeted_and_workspace_regression(self):
        cases = {
            "crates/z80-core/src/lib.rs": "z80_core",
            "crates/sms-vdp/src/lib.rs": "vdp_core",
            "crates/sms-psg/src/lib.rs": "psg_core",
            "crates/sms-fm/src/lib.rs": "fm_core",
            "crates/sms-firmware/src/catalog.rs": "sms_firmware",
        }
        for path, key in cases.items():
            with self.subTest(path=path):
                result = classify_paths([path])
                self.assertTrue(result["rust_workspace"])
                self.assertTrue(result[key])

    def test_sms_integration_paths_run_targeted_and_workspace_regression(self):
        result = classify_paths([
            "crates/sms-machine/src/lib.rs",
            "crates/chronos-coordinator/src/lib.rs",
        ])
        self.assertTrue(result["rust_workspace"])
        self.assertTrue(result["sms_integration"])

    def test_unknown_rust_path_still_requires_full_workspace(self):
        result = classify_paths(["crates/new-unclassified/src/lib.rs"])
        self.assertTrue(result["rust_workspace"])

    def test_component_plus_unknown_path_fails_closed(self):
        result = classify_paths([
            "crates/sms-vdp/src/lib.rs",
            "config/hardware-profiles.json",
        ])
        self.assertTrue(result["rust_workspace"])
        self.assertTrue(result["vdp_core"])


    def test_non_rust_reference_tools_remain_targeted_without_workspace(self):
        result = classify_paths(["tools/vdp-reference/generate_vectors.py"])
        self.assertFalse(result["rust_workspace"])
        self.assertFalse(result["docs_only"])
        self.assertFalse(result["ci_only"])

    def test_legacy_changes_do_not_require_v2_workspace(self):
        result = classify_paths(["legacy/v1/source/native/sms_core/src/lib.rs"])
        self.assertFalse(result["rust_workspace"])
        self.assertFalse(result["docs_only"])
        self.assertFalse(result["ci_only"])

    def test_empty_path_set_fails_closed(self):
        with self.assertRaises(ValueError):
            classify_paths([])


if __name__ == "__main__":
    unittest.main(verbosity=2)
