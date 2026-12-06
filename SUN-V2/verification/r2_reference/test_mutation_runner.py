"""Regression tests for mutation-runner result classification."""
import unittest

from run_mutation_tests import _classify_mutation_output, _failure_test_id


class MutationRunnerClassificationTests(unittest.TestCase):
    def test_failure_id_is_fully_qualified(self):
        line = "FAIL: test_case (test_sample.SampleTests.test_case)"
        self.assertEqual(_failure_test_id(line), "test_sample.SampleTests.test_case")

    def test_subtest_suffix_does_not_change_failure_id(self):
        line = "FAIL: test_case (test_sample.SampleTests.test_case) (value=7)"
        self.assertEqual(_failure_test_id(line), "test_sample.SampleTests.test_case")

    def test_target_assertion_is_killed(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity}) (value=7)\n"
            "Traceback (most recent call last):\n"
            "  File \"test_sample.py\", line 10, in test_case\n"
            "AssertionError: expected invariant\n"
            "R2-MUTATION: exact target assertion\n"
        )
        result = _classify_mutation_output(
            output, 1, {identity}, "R2-MUTATION: exact target assertion"
        )
        self.assertEqual(result["status"], "KILLED")
        self.assertTrue(result["target_test_failed_by_assertion"])

    def test_assertion_from_another_test_is_blocked(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            "FAIL: test_other (test_sample.SampleTests.test_other)\n"
            "Traceback (most recent call last):\n"
            "AssertionError: unrelated\n"
        )
        result = _classify_mutation_output(output, 1, {identity})
        self.assertEqual(result["status"], "BLOCKED")
        self.assertFalse(result["target_test_failed_by_assertion"])

    def test_target_error_is_error_not_killed(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"ERROR: test_case ({identity})\n"
            "Traceback (most recent call last):\n"
            "TypeError: incidental error\n"
        )
        result = _classify_mutation_output(output, 1, {identity})
        self.assertEqual(result["status"], "ERROR")

    def test_unexpected_failure_outside_target_blocks_kill(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity})\nAssertionError: expected\n"
            "FAIL: test_other (test_sample.SampleTests.test_other)\n"
            "AssertionError: unrelated\n"
        )
        result = _classify_mutation_output(output, 1, {identity})
        self.assertEqual(result["status"], "BLOCKED")

    def test_expected_failure_fragment_must_match_when_configured(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity})\\n"
            "Traceback (most recent call last):\\n"
            "AssertionError: expected : R2-MUTATION: exact discriminant\\n"
        )
        result = _classify_mutation_output(
            output, 1, {identity}, "R2-MUTATION: exact discriminant"
        )
        self.assertEqual(result["status"], "KILLED")
        blocked = _classify_mutation_output(
            output, 1, {identity}, "R2-MUTATION: different discriminant"
        )
        self.assertEqual(blocked["status"], "BLOCKED")
    def test_missing_expected_failure_fragment_cannot_kill(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity})\\n"
            "Traceback (most recent call last):\\n"
            "AssertionError: incidental assertion\\n"
        )
        result = _classify_mutation_output(output, 1, {identity})
        self.assertEqual(result["status"], "BLOCKED")
        self.assertFalse(result["target_test_failed_by_assertion"])

    def test_zero_exit_means_survived(self):
        identity = "test_sample.SampleTests.test_case"
        result = _classify_mutation_output("OK\n", 0, {identity})
        self.assertEqual(result["status"], "SURVIVED")


if __name__ == "__main__":
    unittest.main(verbosity=2)
