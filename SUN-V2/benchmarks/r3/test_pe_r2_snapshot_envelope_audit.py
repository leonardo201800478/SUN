"""W09 tests for P-E envelope metadata and explicit non-projection boundaries."""
from __future__ import annotations

import sys
import unittest
from dataclasses import replace
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "verification" / "r2_reference"))
sys.path.insert(0, str(ROOT / "benchmarks" / "r3"))

from p_e_sync_on_demand import SyncDomain, SyncState  # noqa: E402
from r3_candidate_snapshots import SnapshotCode, capture  # noqa: E402
from snapshot_reference import (  # noqa: E402
    DomainState, InterruptRecord, MachineState, SnapshotCode as R2SnapshotCode,
    capture as r2_capture, build_replay_log, build_component_payload,
)
from replay_reference import InputContract
from pe_r2_snapshot_envelope_audit import (  # noqa: E402
    EnvelopeAuditCode, audit_pe_envelope, compare_pe_r2_envelopes,
)


def r2_machine_state(**changes):
    """Build a complete abstract R2 snapshot envelope for projection tests."""
    profile = changes.get("profile", "SMS-NTSC")
    version = changes.get("model_version", "R1-0.3.18")
    profile_revision = f"{profile}-ABSTRACT-R2-1"
    component_names = (
        "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
    )
    values = dict(
        profile=profile,
        model_version=version,
        domains=(DomainState("cpu", Fraction(10), Fraction(1, 3)),),
        watermark=Fraction(8),
        deadlines=(),
        transactions=(),
        interrupts=InterruptRecord(),
        input_cursor=0,
        replay_id="replay-default",
        rom_sha256="1" * 64,
        initial_state_sha256="2" * 64,
        contract_version="R1-v0.3.22",
        causal_line_id="line-root",
        consumed_input_ids=(),
        consumed_input_effects=(),
        profile_revision=profile_revision,
        input_contracts=(InputContract("port-write", ("cpu", "vdp")),),
        required_components=component_names,
        component_payloads=tuple(
            build_component_payload(
                component_identity=name,
                component_kind=name,
                profile=profile,
                profile_revision=profile_revision,
                payload_version="1",
                payload_bytes=f"abstract-fixture:{name}:v1".encode("utf-8"),
            )
            for name in component_names
        ),
        replay_log=build_replay_log(
            replay_id="replay-default",
            rom_sha256="1" * 64,
            profile=profile,
            initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22",
            model_version=version,
            entries=(),
        ),
    )
    values.update(changes)
    return MachineState(**values)


class PeR2EnvelopeAuditTests(unittest.TestCase):
    def _artifact(self):
        state = SyncState(
            domains=(SyncDomain("cpu", Fraction(2), Fraction(8)),),
            transitions=(),
        )
        result = capture(
            "P-E", state, profile="SMS-NTSC",
            model_version="P-E-R3-W09-1", input_cursor=7,
        )
        self.assertEqual(result.code, SnapshotCode.OK)
        return result.artifact

    def test_audits_only_shared_envelope_and_marks_cursor_as_harness_metadata(self):
        result = audit_pe_envelope(self._artifact())
        self.assertEqual(result.code, EnvelopeAuditCode.OK)
        audit = result.audit
        self.assertEqual(audit.profile, "SMS-NTSC")
        self.assertEqual(audit.model_version, "P-E-R3-W09-1")
        self.assertEqual(audit.harness_input_cursor, 7)
        self.assertIn("input_cursor is harness metadata", audit.candidate_only)
        self.assertTrue(any("safe_horizon" in item for item in audit.not_mapped_to_r2))
        self.assertTrue(any("not R2 deadlines" in item for item in audit.not_mapped_to_r2))
        self.assertTrue(any("interrupts/INT-ack" in item for item in audit.not_mapped_to_r2))


    def _r2_artifact(self, profile="SMS-NTSC", version="R2-T11"):
        state = r2_machine_state(
            profile=profile,
            model_version=version,
            domains=(),
            watermark=None,
            deadlines=(),
            transactions=(),
            interrupts=InterruptRecord(),
            input_cursor=0,
            replay_log=build_replay_log(
                replay_id="replay-default",
                rom_sha256="1" * 64,
                profile=profile,
                initial_state_sha256="2" * 64,
                contract_version="R1-v0.3.22",
                model_version=version,
                entries=(),
            ),
        )
        result = r2_capture(state)
        self.assertEqual(result.code, R2SnapshotCode.OK)
        return result.artifact

    def test_compares_only_profile_and_keeps_model_versions_and_cursor_distinct(self):
        result = compare_pe_r2_envelopes(self._artifact(), self._r2_artifact())
        self.assertEqual(result.code, EnvelopeAuditCode.OK)
        comparison = result.comparison
        self.assertTrue(comparison.profile_matches)
        self.assertEqual(comparison.candidate_model_version, "P-E-R3-W09-1")
        self.assertEqual(comparison.r2_model_version, "R2-T11")
        self.assertFalse(comparison.model_versions_comparable)
        self.assertEqual(comparison.harness_input_cursor, 7)
        self.assertFalse(comparison.cursor_comparable_to_r2)
        self.assertTrue(any("different model namespaces" in item
                            for item in comparison.not_comparable))

    def test_profile_mismatch_is_reported_without_claiming_model_equivalence(self):
        result = compare_pe_r2_envelopes(
            self._artifact(), self._r2_artifact(profile="SG-1000")
        )
        self.assertEqual(result.code, EnvelopeAuditCode.MISMATCH)
        self.assertFalse(result.comparison.profile_matches)
        self.assertFalse(result.comparison.model_versions_comparable)


    def test_rejects_tampered_cursor_metadata_before_envelope_audit(self):
        artifact = replace(self._artifact(), input_cursor=6)
        result = audit_pe_envelope(artifact)
        self.assertEqual(result.code, EnvelopeAuditCode.INVALID_INPUT)
        self.assertIsNone(result.audit)
        self.assertIn("metadata disagrees", result.detail)

    def test_rejects_snapshot_digest_tampering_before_envelope_audit(self):
        artifact = replace(self._artifact(), digest="0" * 64)
        result = audit_pe_envelope(artifact)
        self.assertEqual(result.code, EnvelopeAuditCode.INVALID_INPUT)
        self.assertIsNone(result.audit)
        self.assertIn("digest mismatch", result.detail)

    def test_does_not_accept_p_d_artifact_as_p_e_envelope(self):
        artifact = replace(self._artifact(), candidate="P-D")
        result = audit_pe_envelope(artifact)
        self.assertEqual(result.code, EnvelopeAuditCode.UNSUPPORTED)
        self.assertIsNone(result.audit)

    def test_rejects_boolean_cursor_without_producing_audit(self):
        artifact = replace(self._artifact(), input_cursor=True)
        result = audit_pe_envelope(artifact)
        self.assertEqual(result.code, EnvelopeAuditCode.INVALID_INPUT)
        self.assertIsNone(result.audit)


if __name__ == "__main__":
    unittest.main(verbosity=2)
