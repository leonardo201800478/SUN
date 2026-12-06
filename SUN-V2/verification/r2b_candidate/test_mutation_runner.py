"""Regression tests for the R2-B mutation runner classifier."""
import unittest

from run_mutation_tests import (
    _classify_mutation_output,
    _failure_test_id,
    _valid_expected_failure_fragment,
)


class MutationRunnerClassificationTests(unittest.TestCase):
    def test_failure_id_is_fully_qualified(self):
        line = "FAIL: test_case (test_sample.SampleTests.test_case)"
        self.assertEqual(_failure_test_id(line), "test_sample.SampleTests.test_case")

    def test_subtest_suffix_does_not_change_failure_id(self):
        line = "FAIL: test_case (test_sample.SampleTests.test_case) (value=7)"
        self.assertEqual(_failure_test_id(line), "test_sample.SampleTests.test_case")

    def test_exact_target_and_expected_fragment_are_required(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity}) (value=7)\n"
            "Traceback (most recent call last):\n"
            "AssertionError: R2B-MUTATION: expected invariant\n"
        )
        result = _classify_mutation_output(
            output, 1, {identity}, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "KILLED")

    def test_same_method_name_in_other_module_is_not_target_failure(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            "FAIL: test_case (other_module.OtherTests.test_case)\n"
            "AssertionError: R2B-MUTATION: expected invariant\n"
        )
        result = _classify_mutation_output(
            output, 1, identity, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "BLOCKED")

    def test_wrong_assertion_fragment_is_blocked(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity})\n"
            "AssertionError: incidental assertion\n"
        )
        result = _classify_mutation_output(
            output, 1, identity, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "BLOCKED")

    def test_target_error_is_error_not_killed(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"ERROR: test_case ({identity})\n"
            "TypeError: incidental error\n"
        )
        result = _classify_mutation_output(
            output, 1, identity, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "ERROR")

    def test_unrelated_failure_blocks_kill(self):
        identity = "test_sample.SampleTests.test_case"
        output = (
            f"FAIL: test_case ({identity})\n"
            "AssertionError: R2B-MUTATION: expected invariant\n"
            "FAIL: test_other (test_sample.SampleTests.test_other)\n"
            "AssertionError: unrelated\n"
        )
        result = _classify_mutation_output(
            output, 1, identity, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "BLOCKED")

    def test_zero_exit_means_survived(self):
        identity = "test_sample.SampleTests.test_case"
        result = _classify_mutation_output(
            "OK\n", 0, {identity}, "R2B-MUTATION: expected invariant"
        )
        self.assertEqual(result["status"], "SURVIVED")

    def test_all_declared_target_tests_must_fail_with_the_fragment(self):
        first = "test_sample.SampleTests.test_first"
        second = "test_sample.SampleTests.test_second"
        output = (
            f"FAIL: test_first ({first})\\n"
            "AssertionError: R2B-MUTATION: invariant\\n"
            f"FAIL: test_second ({second})\\n"
            "AssertionError: R2B-MUTATION: invariant\\n"
        )
        result = _classify_mutation_output(
            output, 1, {first, second}, "R2B-MUTATION: invariant"
        )
        self.assertEqual(result["status"], "KILLED")

    def test_missing_declared_target_test_blocks_kill(self):
        first = "test_sample.SampleTests.test_first"
        second = "test_sample.SampleTests.test_second"
        output = (
            f"FAIL: test_first ({first})\\n"
            "AssertionError: R2B-MUTATION: invariant\\n"
        )
        result = _classify_mutation_output(
            output, 1, {first, second}, "R2B-MUTATION: invariant"
        )
        self.assertEqual(result["status"], "BLOCKED")

    def test_expected_failure_fragment_must_be_nonblank(self):
        self.assertFalse(_valid_expected_failure_fragment(None))
        self.assertFalse(_valid_expected_failure_fragment(""))
        self.assertFalse(_valid_expected_failure_fragment("   "))
        self.assertTrue(_valid_expected_failure_fragment("R2B-MUTATION: invariant"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
