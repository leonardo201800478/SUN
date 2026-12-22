import unittest

from model import (
    AdapterModel, Blocked, CapacityExceeded, Descriptor, InvalidInput,
    MarkerReceipt, OutOfOrder,
)


def descriptor(
    transaction_id=11, *, address=0xC000, operation="io_write",
    sample_plan=(3, 17), commit_plan=(8, 29), owner=7, generation=2,
):
    return Descriptor(
        owner=owner,
        transaction_id=transaction_id,
        generation=generation,
        operation=operation,
        address=address,
        write_data=0xA5 if operation.endswith("write") else None,
        sample_plan=sample_plan,
        commit_plan=commit_plan,
    )


class DescriptorValidationTests(unittest.TestCase):
    def test_duplicate_sample_and_commit_marker_identities_are_invalid(self):
        with self.assertRaises(InvalidInput):
            descriptor(sample_plan=(10, 10))
        with self.assertRaises(InvalidInput):
            descriptor(commit_plan=(7, 7))

    def test_marker_plan_requires_tuple_of_integer_identities(self):
        with self.assertRaises(InvalidInput):
            descriptor(sample_plan=[10, 40])
        with self.assertRaises(InvalidInput):
            descriptor(commit_plan=(7, True))



class DescriptorIdentityTypeTests(unittest.TestCase):
    def test_identity_fields_reject_boolean_and_non_integer_values(self):
        for field, value in (
            ("owner", True),
            ("transaction_id", False),
            ("generation", 2.0),
            ("owner", "7"),
        ):
            with self.subTest(field=field, value=value), self.assertRaises(InvalidInput):
                descriptor(**{field: value})

    def test_address_and_write_payload_reject_boolean_values(self):
        with self.assertRaises(InvalidInput):
            descriptor(address=True)
        with self.assertRaises(InvalidInput):
            Descriptor(
                owner=7, transaction_id=11, generation=2, operation="io_write",
                address=0xC000, write_data=False,
                sample_plan=(3, 17), commit_plan=(8, 29),
            )

    def test_operation_must_be_non_empty_text(self):
        for operation in ("", None, 7):
            with self.subTest(operation=operation), self.assertRaises(InvalidInput):
                Descriptor(
                    owner=7, transaction_id=11, generation=2, operation=operation,
                    address=0xC000, write_data=0xA5,
                    sample_plan=(3, 17), commit_plan=(8, 29),
                )


class RegistryCapacityTypeTests(unittest.TestCase):
    def test_capacity_requires_positive_non_boolean_integer(self):
        for capacity in (True, False, 1.5, "2", 0, -1):
            with self.subTest(capacity=capacity), self.assertRaises(ValueError):
                AdapterModel(max_entries=capacity)

    def test_restore_rejects_malformed_capacity_as_invalid_snapshot(self):
        with self.assertRaises(InvalidInput):
            AdapterModel.restore({
                "version": AdapterModel.SNAPSHOT_VERSION,
                "max_entries": True,
                "transactions": {},
            })


class BusA01OrderedPrefixTests(unittest.TestCase):
    def test_sample_rejects_later_non_contiguous_id_without_call_or_mutation(self):
        model = AdapterModel()
        tx = model.admit(descriptor(sample_plan=(10, 40)))
        before = model.digest()
        calls = 0

        def forbidden():
            nonlocal calls
            calls += 1
            return "must-not-run"

        with self.assertRaises(OutOfOrder):
            tx.apply_marker("sample", 40, forbidden)

        self.assertEqual(calls, 0)
        self.assertEqual(model.digest(), before)
        self.assertEqual(tx.samples, {})

    def test_commit_rejects_later_marker_before_effect(self):
        model = AdapterModel()
        tx = model.admit(descriptor(commit_plan=(7, 99)))
        before = model.digest()
        calls = 0

        def forbidden():
            nonlocal calls
            calls += 1
            return "must-not-commit"

        with self.assertRaises(OutOfOrder):
            tx.apply_marker("commit", 99, forbidden)

        self.assertEqual(calls, 0)
        self.assertEqual(tx.effects, [])
        self.assertEqual(model.digest(), before)

    def test_declared_order_not_numeric_order(self):
        model = AdapterModel()
        tx = model.admit(descriptor(sample_plan=(40, 10)))
        before = model.digest()
        calls = []
        with self.assertRaises(OutOfOrder):
            tx.apply_marker("sample", 10, lambda: calls.append(10) or "numeric-first")
        self.assertEqual(calls, [])
        self.assertEqual(model.digest(), before)

        first = tx.apply_marker("sample", 40, lambda: calls.append(40) or "declared-first")
        second = tx.apply_marker("sample", 10, lambda: calls.append(10) or "declared-second")
        self.assertEqual(first, MarkerReceipt(40, "declared-first"))
        self.assertEqual(second, MarkerReceipt(10, "declared-second"))
        self.assertEqual(calls, [40, 10])

    def test_sample_prefix_duplicate_and_snapshot_restore(self):
        model = AdapterModel()
        tx = model.admit(descriptor(sample_plan=(10, 40)))
        calls = []

        first = tx.apply_marker("sample", 10, lambda: calls.append("sample-10") or 0x42)
        snap = model.snapshot()
        restored = AdapterModel.restore(snap)
        restored_tx = restored.transactions[tx.descriptor.key]
        before_retry = restored.digest()

        duplicate = restored_tx.apply_marker(
            "sample", 10, lambda: calls.append("duplicate") or 0x99
        )
        self.assertEqual(duplicate, first)
        self.assertEqual(restored.digest(), before_retry)
        self.assertEqual(calls, ["sample-10"])

        second = restored_tx.apply_marker(
            "sample", 40, lambda: calls.append("sample-40") or 0x43
        )
        self.assertEqual(second, MarkerReceipt(40, 0x43))
        self.assertEqual(calls, ["sample-10", "sample-40"])

    def test_commit_prefix_duplicate_and_snapshot_restore(self):
        model = AdapterModel()
        tx = model.admit(descriptor(commit_plan=(7, 99)))
        calls = []
        first = tx.apply_marker("commit", 7, lambda: calls.append(7) or "effect-7")
        restored = AdapterModel.restore(model.snapshot())
        restored_tx = restored.transactions[tx.descriptor.key]
        before = restored.digest()

        self.assertEqual(
            restored_tx.apply_marker("commit", 7, lambda: calls.append("duplicate")),
            first,
        )
        self.assertEqual(restored.digest(), before)
        self.assertEqual(restored_tx.effects, [(7, "effect-7")])
        restored_tx.apply_marker("commit", 99, lambda: calls.append(99) or "effect-99")
        self.assertEqual(calls, [7, 99])
        self.assertEqual(
            restored_tx.effects, [(7, "effect-7"), (99, "effect-99")]
        )

    def test_sample_and_commit_are_independent_ordered_streams(self):
        model = AdapterModel()
        tx = model.admit(descriptor(sample_plan=(10, 40), commit_plan=(7, 99)))
        tx.apply_marker("sample", 10, lambda: "sample")
        # COMMIT has its own prefix and may start at its first marker.
        tx.apply_marker("commit", 7, lambda: "commit")
        self.assertEqual(list(tx.samples), [10])
        self.assertEqual(list(tx.commits), [7])


class BusA04TerminalRetryTests(unittest.TestCase):
    def test_complete_retry_returns_exact_terminal_record_after_restore(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=21, sample_plan=(3,), commit_plan=())
        tx = model.admit(desc)
        tx.apply_marker("sample", 3, lambda: "sampled")
        terminal = model.complete(desc.key, {"read": 0x5A})
        before = model.digest()
        restored = AdapterModel.restore(model.snapshot())

        retry = restored.admit(desc)
        self.assertIs(retry, restored.transactions[desc.key])
        self.assertEqual(retry.status, "completed")
        self.assertEqual(retry.terminal_result, terminal.terminal_result)
        self.assertEqual(restored.digest(), before)

    def test_complete_blocks_until_every_declared_marker_is_applied(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=30, sample_plan=(3, 17), commit_plan=(8,))
        tx = model.admit(desc)
        before = model.digest()
        with self.assertRaises(Blocked):
            model.complete(desc.key, "premature")
        self.assertEqual(model.digest(), before)
        self.assertEqual(tx.status, "pending")

    def test_restore_rejects_completed_snapshot_with_pending_markers(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=31, sample_plan=(3, 17), commit_plan=())
        tx = model.admit(desc)
        tx.status = "completed"
        tx.terminal_result = ("completed", "forged")
        with self.assertRaises(InvalidInput):
            AdapterModel.restore(model.snapshot())

    def test_cancel_retry_returns_exact_terminal_record_after_restore(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=22)
        tx = model.admit(desc)
        terminal = model.cancel(desc.key, "owner-cancelled")
        before = model.digest()
        restored = AdapterModel.restore(model.snapshot())

        retry = restored.admit(desc)
        self.assertEqual(retry.status, "cancelled")
        self.assertEqual(retry.terminal_result, terminal.terminal_result)
        self.assertEqual(restored.digest(), before)

    def test_conflicting_descriptor_is_invalid_before_mutation_and_after_restore(self):
        model = AdapterModel()
        original = descriptor(transaction_id=23, sample_plan=(), commit_plan=())
        model.admit(original)
        model.complete(original.key, ("done", 123))
        restored = AdapterModel.restore(model.snapshot())
        before = restored.digest()
        conflicting = descriptor(transaction_id=23, address=0xC001)

        with self.assertRaises(InvalidInput):
            restored.admit(conflicting)
        self.assertEqual(restored.digest(), before)

    def test_pending_retry_does_not_advance_or_repeat_effects(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=24)
        tx = model.admit(desc)
        calls = []
        receipt = tx.apply_marker("sample", 3, lambda: calls.append(3) or "once")
        before = model.digest()

        retry = model.admit(desc)
        self.assertIs(retry, tx)
        self.assertEqual(retry.samples[3], receipt)
        self.assertEqual(calls, [3])
        self.assertEqual(model.digest(), before)

    def test_failed_retry_is_not_recovery_but_explicit_owner_recovery_is(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=25, sample_plan=(10, 40))
        tx = model.admit(desc)
        calls = []
        tx.apply_marker("sample", 10, lambda: calls.append(10) or "prefix")
        failed = model.fail(desc.key, "injected-after-prefix")
        before_retry = model.digest()

        self.assertIs(model.admit(desc), failed)
        self.assertEqual(failed.status, "failed")
        self.assertEqual(failed.failure, "injected-after-prefix")
        self.assertEqual(calls, [10])
        self.assertEqual(model.digest(), before_retry)

        restored = AdapterModel.restore(model.snapshot())
        restored_tx = restored.transactions[desc.key]
        receipt = restored.recover_sample(
            desc.key, owner=desc.owner, marker_id=40,
            closure=lambda: calls.append(40) or "suffix",
        )
        self.assertEqual(receipt, MarkerReceipt(40, "suffix"))
        self.assertEqual(calls, [10, 40])
        self.assertEqual(list(restored_tx.samples), [10, 40])
        self.assertEqual(restored_tx.failure_history, ["injected-after-prefix"])

    def test_failed_commit_retry_requires_explicit_commit_suffix_recovery(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=32, sample_plan=(), commit_plan=(7, 99))
        tx = model.admit(desc)
        calls = []
        tx.apply_marker("commit", 7, lambda: calls.append(7) or "prefix-effect")
        model.fail(desc.key, "failure-after-first-commit")
        before = model.digest()

        self.assertEqual(model.admit(desc).status, "failed")
        self.assertEqual(model.digest(), before)
        self.assertEqual(calls, [7])

        restored = AdapterModel.restore(model.snapshot())
        recovered = restored.recover_marker(
            desc.key, desc.owner, "commit", 99,
            lambda: calls.append(99) or "suffix-effect",
        )
        self.assertEqual(recovered, MarkerReceipt(99, "suffix-effect"))
        self.assertEqual(calls, [7, 99])
        self.assertEqual(
            restored.transactions[desc.key].effects,
            [(7, "prefix-effect"), (99, "suffix-effect")],
        )

    def test_invalid_recovery_marker_rejections_are_side_effect_free(self):
        cases = (
            ("undeclared", 99, InvalidInput, False),
            ("out-of-order", 20, OutOfOrder, True),
            ("already-applied", 3, InvalidInput, True),
        )
        for label, marker_id, error, apply_prefix in cases:
            with self.subTest(label=label):
                model = AdapterModel()
                desc = descriptor(
                    transaction_id=330 + marker_id,
                    sample_plan=(3, 17, 20),
                )
                tx = model.admit(desc)
                if apply_prefix:
                    tx.apply_marker("sample", 3, lambda: "prefix")
                model.fail(desc.key, "original failure")
                before_digest = model.digest()
                before_history = list(tx.failure_history)
                calls = []

                with self.assertRaises(error):
                    model.recover_marker(
                        desc.key, desc.owner, "sample", marker_id,
                        lambda: calls.append(marker_id) or "unexpected",
                    )

                self.assertEqual(calls, [])
                self.assertEqual(model.digest(), before_digest)
                self.assertEqual(tx.failure_history, before_history)

    def test_wrong_owner_cannot_recover(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=26)
        model.admit(desc)
        model.fail(desc.key, "failure")
        before = model.digest()
        with self.assertRaises(InvalidInput):
            model.recover_sample(
                desc.key, owner=desc.owner + 1, marker_id=3,
                closure=lambda: self.fail("closure must not run"),
            )
        self.assertEqual(model.digest(), before)

    def test_capacity_rejects_without_evicting_terminal_identity(self):
        model = AdapterModel(max_entries=1)
        first = descriptor(transaction_id=27, sample_plan=(), commit_plan=())
        model.admit(first)
        model.complete(first.key, "done")
        before = model.digest()

        with self.assertRaises(CapacityExceeded):
            model.admit(descriptor(transaction_id=28))

        self.assertEqual(model.digest(), before)
        self.assertEqual(model.admit(first).terminal_result, ("completed", "done"))

    def test_restore_rejects_commit_effect_ledger_divergence(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=33, sample_plan=(), commit_plan=(7,))
        tx = model.admit(desc)
        tx.apply_marker("commit", 7, lambda: "committed-effect")
        tx.effects.clear()
        before = model.digest()

        with self.assertRaises(InvalidInput):
            AdapterModel.restore(model.snapshot())
        self.assertEqual(model.digest(), before)

    def test_restore_rejects_non_prefix_snapshot(self):
        model = AdapterModel()
        desc = descriptor(transaction_id=29, sample_plan=(10, 40))
        tx = model.admit(desc)
        tx.samples[40] = MarkerReceipt(40, "corrupt")
        before = model.digest()

        with self.assertRaises(InvalidInput):
            AdapterModel.restore(model.snapshot())
        self.assertEqual(model.digest(), before)


if __name__ == "__main__":
    unittest.main()
