"""Regression tests for strict, structured mutation-runner classification."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import run_mutation_tests as runner


TARGET = "test_sample.SampleTests.test_case"
FRAGMENT = "R2-MUTATION: exact target assertion"


def report(*, executed=(TARGET,), failures=(), errors=(), skipped=()):
    return {
        "tests_run": len(executed),
        "executed_test_ids": list(executed),
        "failures": list(failures),
        "errors": list(errors),
        "skipped_test_ids": list(skipped),
        "runner_error": None,
    }


def failure(message=FRAGMENT, exception_type="AssertionError", test_id=TARGET):
    return {
        "test_id": test_id,
        "exception_type": exception_type,
        "exception_message": message,
    }


class MutationRunnerClassificationTests(unittest.TestCase):
    def classify(self, result, targets=(TARGET,), fragment=FRAGMENT, returncode=0):
        return runner._classify_mutation_results(
            result, returncode, set(targets), fragment
        )

    def test_structured_subprocess_executes_only_declared_target_ids(self):
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary)
            (destination / "test_sample.py").write_text(
                "import unittest\\n"
                "class SampleTests(unittest.TestCase):\\n"
                "    def test_case(self): self.assertTrue(True)\\n"
                "class OtherTests(unittest.TestCase):\\n"
                "    def test_unrelated(self): self.fail('must not run')\\n",
                encoding="utf-8",
            )
            result, returncode, diagnostic = runner._run_structured_unittest(
                destination, os.environ.copy(), (TARGET,),
            )
        self.assertEqual(returncode, 0, diagnostic)
        self.assertEqual(result["executed_test_ids"], [TARGET])
        self.assertEqual(result["tests_run"], 1)
        self.assertEqual(result["failures"], [])
        self.assertEqual(result["errors"], [])

    def test_nonzero_exit_code_cannot_be_overridden_by_success_report(self):
        result = self.classify(report(), returncode=1)
        self.assertEqual(result["status"], "ERROR")

    def test_structured_subprocess_timeout_is_not_a_kill(self):
        with tempfile.TemporaryDirectory() as temporary:
            with patch.object(
                runner.subprocess, "run",
                side_effect=subprocess.TimeoutExpired(cmd="python", timeout=60),
            ):
                payload, returncode, diagnostic = runner._run_structured_unittest(
                    Path(temporary), os.environ.copy(), (TARGET,),
                )
        self.assertIsNone(payload)
        self.assertEqual(returncode, 124)
        self.assertIn("TimeoutExpired", diagnostic)

    def test_exact_target_assertion_message_is_killed(self):
        result = self.classify(report(failures=(failure(),)))
        self.assertEqual(result["status"], "KILLED")
        self.assertTrue(result["target_test_failed_by_assertion"])

    def test_fragment_only_in_traceback_cannot_kill_target(self):
        # Structured exception_message is the AssertionError message only.
        result = self.classify(
            report(failures=(failure("AssertionError without discriminator"),))
        )
        self.assertEqual(result["status"], "ERROR")
        self.assertFalse(result["target_test_failed_by_assertion"])

    def test_target_failure_with_wrong_exception_is_error(self):
        result = self.classify(
            report(failures=(failure(FRAGMENT, "TypeError"),))
        )
        self.assertEqual(result["status"], "ERROR")

    def test_unrelated_test_failure_blocks_kill(self):
        result = self.classify(
            report(
                failures=(
                    failure(),
                    failure("unrelated", test_id="test_sample.OtherTests.test_other"),
                )
            )
        )
        self.assertEqual(result["status"], "BLOCKED")

    def test_target_not_executed_is_blocked(self):
        result = self.classify(report(executed=()))
        self.assertEqual(result["status"], "BLOCKED")

    def test_skipped_target_is_blocked(self):
        result = self.classify(report(skipped=(TARGET,)))
        self.assertEqual(result["status"], "BLOCKED")

    def test_target_without_expected_failure_survives(self):
        result = self.classify(report())
        self.assertEqual(result["status"], "SURVIVED")

    def test_unittest_import_error_is_error(self):
        result = self.classify(
            report(
                executed=("test_bad._FailedTest.test_bad",),
                errors=(
                    failure("No module named test_bad", "ModuleNotFoundError",
                            "test_bad._FailedTest.test_bad"),
                ),
            )
        )
        self.assertEqual(result["status"], "ERROR")

    def test_runner_process_failure_is_error(self):
        result = self.classify(report(failures=(failure(),)), returncode=1)
        self.assertEqual(result["status"], "ERROR")

    def test_target_ids_reject_empty_and_malformed_values(self):
        self.assertIsNone(runner._validate_target_ids(""))
        self.assertIsNone(runner._validate_target_ids((" ",)))
        self.assertIsNone(runner._validate_target_ids("SampleTests.test_case"))
        self.assertIsNone(runner._validate_target_ids("test_sample.SampleTests.bad method"))

    def test_target_ids_reject_duplicates(self):
        self.assertIsNone(runner._validate_target_ids((TARGET, TARGET)))

    def test_target_ids_accept_unique_fully_qualified_values(self):
        self.assertEqual(
            runner._validate_target_ids((TARGET, "pkg.test_other.Other.test_case")),
            (TARGET, "pkg.test_other.Other.test_case"),
        )

    def test_missing_fragment_is_invalid(self):
        self.assertFalse(runner._valid_expected_failure_fragment(None))
        self.assertFalse(runner._valid_expected_failure_fragment(""))
        self.assertFalse(runner._valid_expected_failure_fragment("  "))
        self.assertTrue(runner._valid_expected_failure_fragment(FRAGMENT))

    def test_invalid_mutant_descriptor_never_starts_subprocess(self):
        with patch.object(runner, "_run_structured_unittest") as execute:
            result = runner.run_mutant(
                name="invalid",
                old="same",
                new="same",
                target_test=TARGET,
                expected_failure_fragment=FRAGMENT,
            )
        self.assertEqual(result["status"], "INVALID")
        execute.assert_not_called()

    def test_missing_anchor_is_invalid_before_subprocess(self):
        with patch.object(runner, "_run_structured_unittest") as execute:
            result = runner.run_mutant(
                name="missing-anchor",
                old="SUN-R2-ANCHOR-THAT-DOES-NOT-EXIST",
                new="replacement",
                target_test=TARGET,
                expected_failure_fragment=FRAGMENT,
            )
        self.assertEqual(result["status"], "INVALID")
        execute.assert_not_called()

    def test_invalid_target_ids_are_rejected_before_subprocess(self):
        with patch.object(runner, "_run_structured_unittest") as execute:
            result = runner.run_mutant(
                name="invalid-target",
                old="old",
                new="new",
                target_test=(TARGET, TARGET),
                expected_failure_fragment=FRAGMENT,
            )
        self.assertEqual(result["status"], "INVALID")
        execute.assert_not_called()


if __name__ == "__main__":
    unittest.main(verbosity=2)
