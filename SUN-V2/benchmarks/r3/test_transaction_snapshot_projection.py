"""W09 executable matrix for the shared R3 TransactionBook -> R2 snapshot fields."""
from __future__ import annotations

import sys
import unittest
from fractions import Fraction
from pathlib import Path
from dataclasses import replace

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "verification" / "r2_reference"))

from p_d_discrete_agenda import AgendaState  # noqa: E402
from p_e_sync_on_demand import SyncDomain, SyncState  # noqa: E402
from r3_transaction_core import (  # noqa: E402
    MarkerKind, Transaction, TransactionBook, TxMarker, TxSpec, TxState,
)
from snapshot_reference import (  # noqa: E402
    InterruptRecord, MachineState, SnapshotCode, TransactionState,
    capture, restore, build_replay_log, build_component_payload,
)
from replay_reference import InputContract
from transaction_snapshot_projection import (  # noqa: E402
    TransactionProjectionCode, project_transaction_book,
)


def r2_machine_state(**changes):
    """Build a valid abstract R2 snapshot envelope for transaction projection."""
    profile = changes.get("profile", "SMS-NTSC")
    version = changes.get("model_version", "R1-0.3.18")
    profile_revision = "SMS-NTSC-ABSTRACT-R2-1"
    component_names = (
        "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
    )
    values = dict(
        profile=profile, model_version=version, domains=(), watermark=None,
        deadlines=(), transactions=(), interrupts=InterruptRecord(), input_cursor=0,
        replay_id="replay-default", rom_sha256="1" * 64,
        initial_state_sha256="2" * 64, contract_version="R1-v0.3.22",
        causal_line_id="line-root", consumed_input_ids=(), consumed_input_effects=(),
        profile_revision=profile_revision,
        input_contracts=(InputContract("port-write", ("cpu", "vdp")),),
        required_components=component_names,
        component_payloads=tuple(
            build_component_payload(
                component_identity=name, component_kind=name, profile=profile,
                profile_revision=profile_revision, payload_version="1",
                payload_bytes=f"abstract-fixture:{name}:v1".encode("utf-8"),
            ) for name in component_names
        ),
        replay_log=build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64, profile=profile,
            initial_state_sha256="2" * 64, contract_version="R1-v0.3.22",
            model_version=version, entries=(),
        ),
    )
    values.update(changes)
    return MachineState(**values)


def candidate_book():
    marker = TxMarker("sample-next", MarkerKind.SAMPLE, Fraction(2))
    spec = TxSpec(
        identity="tx-shared",
        generation=4,
        origin="cpu",
        destination="vdp",
        operation="read",
        profile="SMS-NTSC",
        payload="request",
        admitted_at=Fraction(0),
        start_at=Fraction(1),
        duration_base=Fraction(5),
        automatic_tws=2,
        external_tws=3,
        markers=(marker,),
    )
    records = (
        Transaction(spec, TxState.CREATED, Fraction(0)),
        Transaction(spec, TxState.IN_PROGRESS, Fraction(1)),
        Transaction(spec, TxState.WAITING, Fraction(1), wait_source="external"),
        Transaction(spec, TxState.READY, Fraction(2), ready_marker="sample-next"),
        Transaction(
            spec,
            TxState.COMPLETED,
            Fraction(5),
            base_consumed=Fraction(5),
            automatic_tw_consumed=2,
            external_tw_consumed=3,
            sampled=(("sample-next", "sampled-value"),),
        ),
        Transaction(spec, TxState.CANCELLED, Fraction(1)),
        Transaction(spec, TxState.FAILED, Fraction(2), failure="device fault"),
    )
    # Use distinct stable IDs for each lifecycle row in the comparison matrix.
    return TransactionBook(tuple(
        Transaction(
            spec=TxSpec(
                identity=f"tx-{index}-{item.state.value.lower()}",
                generation=spec.generation,
                origin=spec.origin,
                destination=spec.destination,
                operation=spec.operation,
                profile=spec.profile,
                payload=spec.payload,
                admitted_at=spec.admitted_at,
                start_at=spec.start_at,
                duration_base=spec.duration_base,
                automatic_tws=spec.automatic_tws,
                external_tws=spec.external_tws,
                markers=spec.markers,
            ),
            state=item.state,
            progress_common=item.progress_common,
            base_consumed=item.base_consumed,
            automatic_tw_consumed=item.automatic_tw_consumed,
            external_tw_consumed=item.external_tw_consumed,
            ready_marker=item.ready_marker,
            wait_source=item.wait_source,
            sampled=item.sampled,
            committed=item.committed,
            failure=item.failure,
        )
        for index, item in enumerate(records)
    ))


class TransactionSnapshotProjectionTests(unittest.TestCase):
    def test_maps_r2_compatible_lifecycle_states_and_roundtrips_through_r2(self):
        full_book = candidate_book()
        r2_compatible_book = TransactionBook(tuple(
            item for item in full_book.transactions if item.state is not TxState.WAITING
        ))
        projected = project_transaction_book(r2_compatible_book)
        self.assertEqual(projected.code, TransactionProjectionCode.OK)
        expected_states = {
            TxState.CREATED: TransactionState.CREATED,
            TxState.IN_PROGRESS: TransactionState.IN_PROGRESS,
            TxState.READY: TransactionState.READY,
            TxState.COMPLETED: TransactionState.COMPLETED,
            TxState.CANCELLED: TransactionState.CANCELLED,
            TxState.FAILED: TransactionState.FAILED,
        }
        actual = {record.state for record in projected.projection.records}
        self.assertEqual(actual, set(expected_states.values()))

        state = r2_machine_state(
            profile="SMS-NTSC",
            model_version="R1-0.3.18",
            domains=(),
            watermark=None,
            deadlines=(),
            transactions=projected.projection.records,
            interrupts=InterruptRecord(),
            input_cursor=0,
            replay_log=build_replay_log(
                replay_id="replay-default",
                rom_sha256="1" * 64,
                profile="SMS-NTSC",
                initial_state_sha256="2" * 64,
                contract_version="R1-v0.3.22",
                model_version="R1-0.3.18",
                entries=(),
            ),
        )
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            state, captured.artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.18",
            restore_operation_id="r3-transaction-projection-restore",
            parent_causal_line_id=state.causal_line_id,
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state.transactions, projected.projection.records)

    def test_waiting_candidate_label_is_not_a_complete_r2_wait_cycle(self):
        projected = project_transaction_book(candidate_book())
        self.assertEqual(projected.code, TransactionProjectionCode.OK)
        waiting = next(
            item for item in projected.projection.records
            if item.state is TransactionState.WAITING
        )
        self.assertEqual(waiting.wait_source, "external")
        self.assertTrue(any("WAIT/TW" in item for item in projected.projection.unrepresented))

        state = r2_machine_state(transactions=projected.projection.records)
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT)
        self.assertIn("complete WAIT/TW payload", captured.detail)
        self.assertIs(captured.active_state, state)
        self.assertIsNone(captured.artifact)

    def test_same_transaction_projection_is_reachable_from_both_candidate_states(self):
        book = candidate_book()
        pd_state = AgendaState(transactions=book)
        pe_state = SyncState(
            domains=(SyncDomain("cpu", Fraction(0), Fraction(10)),),
            transitions=(),
            transactions=book,
        )
        pd_projection = project_transaction_book(pd_state.transactions)
        pe_projection = project_transaction_book(pe_state.transactions)
        self.assertEqual(pd_projection.code, TransactionProjectionCode.OK)
        self.assertEqual(pe_projection.code, TransactionProjectionCode.OK)
        self.assertEqual(pd_projection.projection, pe_projection.projection)

    def test_preserves_only_explicitly_shared_coordinates(self):
        projected = project_transaction_book(candidate_book()).projection
        ready = next(item for item in projected.records if item.state is TransactionState.READY)
        failed = next(item for item in projected.records if item.state is TransactionState.FAILED)
        self.assertEqual(ready.next_marker, "sample-next")
        self.assertEqual(failed.error, "device fault")
        self.assertTrue(any("marker IDs" in item for item in projected.unrepresented))
        self.assertTrue(any("pending_effects" in item for item in projected.unrepresented))
        self.assertTrue(any("TW budgets" in item for item in projected.unrepresented))
        self.assertTrue(any("WAIT/TW" in item for item in projected.unrepresented))
        self.assertTrue(any("recoveries" in item for item in projected.unrepresented))

    def test_projection_rejects_waiting_without_required_wait_source(self):
        book = candidate_book()
        invalid_tx = replace(
            book.transactions[0], state=TxState.WAITING, wait_source=None
        )
        result = project_transaction_book(TransactionBook((invalid_tx,)))
        self.assertEqual(result.code, TransactionProjectionCode.INVALID_INPUT)
        self.assertIsNone(result.projection)
        self.assertIn("wait source", result.detail)

    def test_projection_rejects_failed_without_required_error(self):
        book = candidate_book()
        invalid_tx = replace(
            book.transactions[0], state=TxState.FAILED, failure=None
        )
        result = project_transaction_book(TransactionBook((invalid_tx,)))
        self.assertEqual(result.code, TransactionProjectionCode.INVALID_INPUT)
        self.assertIsNone(result.projection)
        self.assertIn("non-empty error", result.detail)

    def test_invalid_candidate_book_is_rejected_without_projection(self):
        invalid = TransactionBook((candidate_book().transactions[0],
                                   candidate_book().transactions[0]))
        result = project_transaction_book(invalid)
        self.assertEqual(result.code, TransactionProjectionCode.INVALID_INPUT)
        self.assertIsNone(result.projection)


if __name__ == "__main__":
    unittest.main(verbosity=2)
