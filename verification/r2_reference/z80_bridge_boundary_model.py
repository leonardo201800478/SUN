"""Independent, test-only model of the Z80/CHRONOS boundary handshake.

This model is deliberately smaller than a scheduler. Boundaries are assumed to
have been admitted by an external causal coordinator; this module does not model
deadline lifecycle, watermark admission, physical phase, or event dispatch.
"""
from __future__ import annotations

from dataclasses import dataclass
from fractions import Fraction
from typing import Iterable, TypeAlias

BoundaryIdentity: TypeAlias = tuple[str, int, int]


@dataclass(frozen=True)
class Boundary:
    """An already-admitted deadline or externally owned causal boundary."""

    source: str
    owner: str
    identity: int
    generation: int
    at: Fraction

    @property
    def key(self) -> BoundaryIdentity:
        """Return the stable owner/identity/generation tuple."""
        return (self.owner, self.identity, self.generation)


@dataclass(frozen=True)
class TStateGrant:
    """A single T-state edge made available to the CPU continuation."""

    token: int
    edge_index: int
    at: Fraction


@dataclass(frozen=True)
class PendingBoundary:
    """An unresolved boundary; edge_index is set only at an endpoint tie."""

    at: Fraction
    identities: frozenset[BoundaryIdentity]
    edge_index: int | None


@dataclass(frozen=True)
class Decision:
    """Observable result of one model operation."""

    kind: str
    at: Fraction
    sources: frozenset[str] = frozenset()
    identities: frozenset[BoundaryIdentity] = frozenset()
    grant: TStateGrant | None = None


class BoundaryHandshakeModel:
    """Reference state machine for one CPU T-state against external limits.

    The model distinguishes reaching a common-time edge from allowing the CPU
    to consume that edge. An obligation tied at the edge leaves a pending edge
    token; resolving it releases the same edge without advancing time again.
    """

    def __init__(
        self,
        period: Fraction,
        *,
        epoch: Fraction = Fraction(0),
        integral_edges_only: bool = True,
    ) -> None:
        period = Fraction(period)
        epoch = Fraction(epoch)
        if period <= 0:
            raise ValueError("T-state period must be positive")
        self.period = period
        self.epoch = epoch
        self.integral_edges_only = integral_edges_only
        self.current_time = epoch
        self.completed_tstates = 0
        self.reached_edges = 0
        self.pending_boundary: PendingBoundary | None = None
        self.pending_grant: TStateGrant | None = None
        self.next_token = 1

    def next_edge(self) -> Fraction:
        """Return the next CPU edge not yet consumed by the CPU continuation."""
        return self.epoch + (self.completed_tstates + 1) * self.period

    def state_fingerprint(self) -> tuple[object, ...]:
        """Return all model state for atomicity assertions in tests."""
        return (
            self.current_time,
            self.completed_tstates,
            self.reached_edges,
            self.pending_boundary,
            self.pending_grant,
            self.next_token,
        )

    def grant_next(
        self,
        safe_horizon: Fraction,
        boundaries: Iterable[Boundary] = (),
    ) -> Decision:
        """Advance to the earliest limit or issue the next T-state grant.

        Safe horizon is a progress limit, not itself an unresolved obligation.
        A deadline/external/causal boundary tied at the CPU edge is an endpoint
        obligation and therefore prevents an immediate CPU grant.
        """
        if self.pending_boundary is not None or self.pending_grant is not None:
            return Decision("Pending", self.current_time)

        safe_horizon = Fraction(safe_horizon)
        if safe_horizon < self.current_time:
            return Decision("ConstraintBeforeCurrent", self.current_time)

        edge = self.next_edge()
        if self.integral_edges_only and edge.denominator != 1:
            return Decision("NonIntegralEdge", self.current_time)

        active_boundaries = tuple(boundaries)
        for boundary in active_boundaries:
            if Fraction(boundary.at) <= self.current_time:
                return Decision("LateInput", self.current_time)

        candidates = [(safe_horizon, "safe_horizon", None)]
        candidates.extend(
            (Fraction(boundary.at), boundary.source, boundary)
            for boundary in active_boundaries
        )
        limit = min([edge, *(candidate[0] for candidate in candidates)])
        sources = {
            source for at, source, _boundary in candidates if at == limit
        }
        tied_boundaries = tuple(
            boundary
            for at, _source, boundary in candidates
            if at == limit and boundary is not None
        )
        identities = frozenset(boundary.key for boundary in tied_boundaries)

        if limit < edge:
            self.current_time = limit
            if tied_boundaries:
                self.pending_boundary = PendingBoundary(
                    at=limit,
                    identities=identities,
                    edge_index=None,
                )
            return Decision(
                "StoppedAt",
                limit,
                frozenset(sources),
                identities,
            )

        self.current_time = edge
        self.reached_edges += 1
        sources.add("requested_target")
        if tied_boundaries:
            self.pending_boundary = PendingBoundary(
                at=edge,
                identities=identities,
                edge_index=self.reached_edges,
            )
            return Decision(
                "StoppedAtEndpoint",
                edge,
                frozenset(sources),
                identities,
            )

        grant = self._new_grant(self.reached_edges, edge)
        self.pending_grant = grant
        return Decision("Granted", edge, frozenset(sources), grant=grant)

    def release_pending_boundary(
        self,
        resolved: Iterable[BoundaryIdentity],
        *,
        causal_order_approved: bool,
    ) -> Decision:
        """Resolve an obligation; release the same edge only for endpoint ties.

        The caller supplies the causal-order decision. False represents an
        unresolved/UNKNOWN non-commutative ordering and leaves state untouched.
        """
        pending = self.pending_boundary
        if pending is None or self.pending_grant is not None:
            return Decision("NoPendingBoundary", self.current_time)

        resolved_set = frozenset(resolved)
        unresolved = pending.identities - resolved_set
        if unresolved:
            return Decision(
                "Blocked",
                self.current_time,
                identities=frozenset(unresolved),
            )
        if not causal_order_approved:
            return Decision(
                "IndeterminateCausalOrder",
                self.current_time,
                identities=pending.identities,
            )

        self.pending_boundary = None
        if pending.edge_index is None:
            return Decision(
                "BoundaryResolved",
                self.current_time,
                identities=pending.identities,
            )

        grant = self._new_grant(pending.edge_index, pending.at)
        self.pending_grant = grant
        return Decision(
            "GrantedAfterResolution",
            pending.at,
            identities=pending.identities,
            grant=grant,
        )

    def complete_grant(self, grant: TStateGrant) -> Decision:
        """Consume the currently issued grant exactly once."""
        if (
            self.pending_grant != grant
            or grant.edge_index != self.completed_tstates + 1
        ):
            return Decision("StaleGrant", self.current_time)

        self.completed_tstates += 1
        self.pending_grant = None
        return Decision("Completed", self.current_time)

    def _new_grant(self, edge_index: int, at: Fraction) -> TStateGrant:
        grant = TStateGrant(self.next_token, edge_index, at)
        self.next_token += 1
        return grant
