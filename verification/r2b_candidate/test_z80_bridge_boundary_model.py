"""Discriminating tests for the Z80/CHRONOS boundary handshake model."""
from fractions import Fraction
import unittest

from z80_bridge_boundary_model import Boundary, BoundaryHandshakeModel


def boundary(
    source: str,
    at: int,
    *,
    owner: str = "vdp",
    identity: int = 1,
    generation: int = 1,
) -> Boundary:
    return Boundary(
        source=source,
        owner=owner,
        identity=identity,
        generation=generation,
        at=Fraction(at),
    )


class Z80BridgeBoundaryHandshakeTests(unittest.TestCase):
    def test_safe_horizon_before_edge_stops_without_consuming_tstate(self):
        model = BoundaryHandshakeModel(Fraction(3))
        decision = model.grant_next(Fraction(2))

        self.assertEqual((decision.kind, decision.at), ("StoppedAt", Fraction(2)))
        self.assertEqual(model.completed_tstates, 0)
        self.assertEqual(model.reached_edges, 0)
        self.assertIsNone(model.pending_boundary)

    def test_safe_horizon_equal_to_edge_allows_grant_when_no_obligation_exists(self):
        model = BoundaryHandshakeModel(Fraction(3))
        decision = model.grant_next(Fraction(3))

        self.assertEqual(decision.kind, "Granted")
        self.assertEqual(decision.at, Fraction(3))
        self.assertIn("safe_horizon", decision.sources)
        self.assertIn("requested_target", decision.sources)

    def test_deadline_before_edge_requires_resolution_before_retry(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("deadline", 2)
        stopped = model.grant_next(Fraction(10), [obligation])

        self.assertEqual(stopped.kind, "StoppedAt")
        self.assertEqual(stopped.at, Fraction(2))
        self.assertEqual(model.grant_next(Fraction(10)).kind, "Pending")

        resolved = model.release_pending_boundary(
            [obligation.key],
            causal_order_approved=True,
        )
        self.assertEqual(resolved.kind, "BoundaryResolved")
        granted = model.grant_next(Fraction(10))
        self.assertEqual(granted.kind, "Granted")
        self.assertEqual(granted.grant.at, Fraction(3))
        self.assertEqual(model.reached_edges, 1)

    def test_external_boundary_before_edge_stops_without_grant(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("external", 1)
        decision = model.grant_next(Fraction(10), [obligation])

        self.assertEqual(decision.kind, "StoppedAt")
        self.assertIsNone(decision.grant)
        self.assertEqual(model.completed_tstates, 0)
        self.assertEqual(model.grant_next(Fraction(10)).kind, "Pending")

    def test_causal_boundary_before_edge_preserves_identity(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("causal", 2)
        decision = model.grant_next(Fraction(10), [obligation])

        self.assertEqual(decision.kind, "StoppedAt")
        self.assertEqual(decision.identities, frozenset({obligation.key}))

    def test_deadline_at_edge_stops_at_endpoint_without_cpu_grant(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("deadline", 3)
        decision = model.grant_next(Fraction(10), [obligation])

        self.assertEqual(decision.kind, "StoppedAtEndpoint")
        self.assertEqual(model.current_time, Fraction(3))
        self.assertEqual(model.reached_edges, 1)
        self.assertEqual(model.completed_tstates, 0)
        self.assertIsNotNone(model.pending_boundary)
        self.assertIsNone(model.pending_grant)

    def test_multiple_obligations_tied_at_edge_are_preserved_as_a_set(self):
        model = BoundaryHandshakeModel(Fraction(3))
        deadline = boundary("deadline", 3, owner="vdp", identity=1)
        external = boundary("external", 3, owner="bus", identity=2)
        decision = model.grant_next(Fraction(3), [deadline, external])

        self.assertEqual(decision.kind, "StoppedAtEndpoint")
        self.assertEqual(
            decision.identities,
            frozenset({deadline.key, external.key}),
        )
        self.assertEqual(
            decision.sources,
            frozenset({"safe_horizon", "deadline", "external", "requested_target"}),
        )

    def test_endpoint_waits_for_all_tied_obligations(self):
        model = BoundaryHandshakeModel(Fraction(3))
        deadline = boundary("deadline", 3, identity=1)
        external = boundary("external", 3, owner="bus", identity=2)
        model.grant_next(Fraction(10), [deadline, external])

        decision = model.release_pending_boundary(
            [deadline.key],
            causal_order_approved=True,
        )
        self.assertEqual(decision.kind, "Blocked")
        self.assertEqual(decision.identities, frozenset({external.key}))
        self.assertIsNotNone(model.pending_boundary)
        self.assertIsNone(model.pending_grant)

    def test_unknown_causal_order_blocks_release_without_mutation(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("deadline", 3)
        model.grant_next(Fraction(10), [obligation])
        before = model.state_fingerprint()

        decision = model.release_pending_boundary(
            [obligation.key],
            causal_order_approved=False,
        )
        self.assertEqual(decision.kind, "IndeterminateCausalOrder")
        self.assertEqual(model.state_fingerprint(), before)

    def test_resolving_endpoint_releases_same_edge_without_advancing_again(self):
        model = BoundaryHandshakeModel(Fraction(3))
        obligation = boundary("deadline", 3)
        stopped = model.grant_next(Fraction(10), [obligation])
        before_time = model.current_time
        before_edges = model.reached_edges

        decision = model.release_pending_boundary(
            [obligation.key],
            causal_order_approved=True,
        )
        self.assertEqual(decision.kind, "GrantedAfterResolution")
        self.assertEqual(decision.grant.at, Fraction(3))
        self.assertEqual(model.current_time, before_time)
        self.assertEqual(model.reached_edges, before_edges)
        self.assertEqual(model.complete_grant(decision.grant).kind, "Completed")
        self.assertEqual(model.completed_tstates, 1)

    def test_boundary_after_edge_does_not_limit_next_tstate(self):
        model = BoundaryHandshakeModel(Fraction(3))
        decision = model.grant_next(
            Fraction(10),
            [boundary("deadline", 4)],
        )

        self.assertEqual(decision.kind, "Granted")
        self.assertEqual(decision.at, Fraction(3))

    def test_fractional_edge_is_rejected_without_mutation(self):
        model = BoundaryHandshakeModel(Fraction(3, 2))
        before = model.state_fingerprint()

        decision = model.grant_next(Fraction(10))

        self.assertEqual(decision.kind, "NonIntegralEdge")
        self.assertEqual(model.state_fingerprint(), before)

    def test_old_grant_cannot_complete_twice(self):
        model = BoundaryHandshakeModel(Fraction(3))
        grant = model.grant_next(Fraction(10)).grant
        self.assertEqual(model.complete_grant(grant).kind, "Completed")
        before = model.state_fingerprint()

        self.assertEqual(model.complete_grant(grant).kind, "StaleGrant")
        self.assertEqual(model.state_fingerprint(), before)

    def test_late_boundary_is_rejected_before_mutation(self):
        model = BoundaryHandshakeModel(Fraction(3))
        model.current_time = Fraction(2)
        before = model.state_fingerprint()

        decision = model.grant_next(
            Fraction(10),
            [boundary("deadline", 2)],
        )

        self.assertEqual(decision.kind, "LateInput")
        self.assertEqual(model.state_fingerprint(), before)

    def test_safe_horizon_before_later_boundary_wins_without_admitting_it_as_pending(self):
        model = BoundaryHandshakeModel(Fraction(3))
        later = boundary("deadline", 3)
        decision = model.grant_next(Fraction(2), [later])

        self.assertEqual(decision.kind, "StoppedAt")
        self.assertEqual(decision.at, Fraction(2))
        self.assertIsNone(model.pending_boundary)
        self.assertEqual(model.reached_edges, 0)

    def test_horizon_before_current_is_rejected_atomically(self):
        model = BoundaryHandshakeModel(Fraction(3))
        model.current_time = Fraction(2)
        before = model.state_fingerprint()

        decision = model.grant_next(Fraction(1))

        self.assertEqual(decision.kind, "ConstraintBeforeCurrent")
        self.assertEqual(model.state_fingerprint(), before)


if __name__ == "__main__":
    unittest.main()
