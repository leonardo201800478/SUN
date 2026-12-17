#!/usr/bin/env python3
"""Unit tests for the fail-closed SUN V2 path classifier."""

import unittest

from classify_change_impact import classify_paths


class ChangeImpactClassificationTests(unittest.TestCase):
    def test_markdown_and_docs_text_only_are_docs_only(self):
        result = classify_paths([
            "README.md",
            "SUN-V2/ROADMAP.md",
            "SUN-V2/docs/research/notes.txt",
            "docs/architecture/design.rst",
            "docs/ui/example.mdx",
        ])
        self.assertEqual(result, {"docs_only": True, "rust_workspace": False})

    def test_mixed_documentation_and_rust_requires_workspace(self):
        result = classify_paths([
            "SUN-V2/README.md",
            "SUN-V2/crates/z80-core/src/lib.rs",
        ])
        self.assertEqual(result, {"docs_only": False, "rust_workspace": True})

    def test_unclassified_json_requires_workspace(self):
        result = classify_paths(["SUN-V2/config/hardware-profiles.json"])
        self.assertEqual(result, {"docs_only": False, "rust_workspace": True})

    def test_plain_text_outside_docs_requires_workspace(self):
        result = classify_paths(["SUN-V2/verification/expected-output.txt"])
        self.assertEqual(result, {"docs_only": False, "rust_workspace": True})

    def test_extensionless_or_unknown_path_requires_workspace(self):
        for path in ("LICENSE", ".cargo/config", "SUN-V2/tools/data.bin"):
            with self.subTest(path=path):
                result = classify_paths([path])
                self.assertTrue(result["rust_workspace"])
                self.assertFalse(result["docs_only"])

    def test_suffix_matching_is_case_insensitive(self):
        result = classify_paths(["docs/ADR/Decision.MD"])
        self.assertTrue(result["docs_only"])

    def test_path_with_trailing_space_is_not_silently_normalized(self):
        result = classify_paths(["README.md "])
        self.assertFalse(result["docs_only"])
        self.assertTrue(result["rust_workspace"])

    def test_empty_path_set_fails_closed(self):
        with self.assertRaises(ValueError):
            classify_paths([])


if __name__ == "__main__":
    unittest.main(verbosity=2)
