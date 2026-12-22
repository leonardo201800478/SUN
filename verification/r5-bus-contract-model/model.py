"""Independent disposable reference model for R1 bus transaction retry semantics.

This is a contract model, not production code and not a hardware timing oracle.
Run with: python -m unittest discover -s SUN-V2/verification/r5-bus-contract-model -v
"""
from __future__ import annotations

from copy import deepcopy
from dataclasses import asdict, dataclass, field
import hashlib
import json
from typing import Callable, Any


class ContractError(Exception):
    """Base class for deterministic contract rejection."""


class InvalidInput(ContractError):
    """Identity is reused with an incompatible descriptor or command."""


class OutOfOrder(ContractError):
    """A marker is not the first still-pending marker in its own stream."""


class Blocked(ContractError):
    """A required marker or dependency is still pending."""


class CapacityExceeded(ContractError):
    """Admission rejected without evicting retained transaction history."""


@dataclass(frozen=True)
class Descriptor:
    owner: int
    transaction_id: int
    generation: int
    operation: str
    address: int
    write_data: int | None
    sample_plan: tuple[int, ...] = ()
    commit_plan: tuple[int, ...] = ()

    def __post_init__(self) -> None:
        for label, value in (
            ("owner", self.owner),
            ("transaction_id", self.transaction_id),
            ("generation", self.generation),
            ("address", self.address),
        ):
            if not isinstance(value, int) or isinstance(value, bool):
                raise InvalidInput(f"{label} must be an integer identity/value")
        if not isinstance(self.operation, str) or not self.operation:
            raise InvalidInput("operation must be a non-empty string")
        if self.write_data is not None and (
            not isinstance(self.write_data, int) or isinstance(self.write_data, bool)
        ):
            raise InvalidInput("write_data must be an integer or None")
        for label, plan in (("SAMPLE", self.sample_plan), ("COMMIT", self.commit_plan)):
            if not isinstance(plan, tuple) or any(
                not isinstance(marker, int) or isinstance(marker, bool)
                for marker in plan
            ):
                raise InvalidInput(f"{label} marker plan must contain integer identities")
            if len(set(plan)) != len(plan):
                raise InvalidInput(f"{label} marker identities must be unique")

    @property
    def key(self) -> tuple[int, int, int]:
        return (self.owner, self.transaction_id, self.generation)


@dataclass(frozen=True)
class MarkerReceipt:
    marker_id: int
    value: Any


@dataclass
class Transaction:
    descriptor: Descriptor
    status: str = "pending"
    samples: dict[int, MarkerReceipt] = field(default_factory=dict)
    commits: dict[int, MarkerReceipt] = field(default_factory=dict)
    effects: list[Any] = field(default_factory=list)
    terminal_result: Any = None
    failure: str | None = None
    failure_history: list[str] = field(default_factory=list)

    def apply_marker(
        self, stream: str, marker_id: int, closure: Callable[[], Any]
    ) -> MarkerReceipt:
        """Apply only the next declared marker; identical retries return receipt."""
        if self.status != "pending":
            raise InvalidInput("marker execution requires a pending transaction")
        if stream == "sample":
            plan, records = self.descriptor.sample_plan, self.samples
        elif stream == "commit":
            plan, records = self.descriptor.commit_plan, self.commits
        else:
            raise InvalidInput("unknown marker stream")

        if marker_id not in plan:
            raise InvalidInput("marker is not declared by this descriptor")
        if marker_id in records:
            return records[marker_id]

        next_pending = next((item for item in plan if item not in records), None)
        if marker_id != next_pending:
            raise OutOfOrder(
                f"{stream} marker {marker_id} is not next pending marker {next_pending}"
            )

        # The external closure is deliberately after all validation.
        value = closure()
        receipt = MarkerReceipt(marker_id, value)
        records[marker_id] = receipt
        if stream == "commit":
            self.effects.append((marker_id, value))
        return receipt


class AdapterModel:
    """Reference identity registry; it intentionally does not silently evict."""

    SNAPSHOT_VERSION = 1

    def __init__(self, max_entries: int | None = None) -> None:
        if max_entries is not None and (
            not isinstance(max_entries, int) or isinstance(max_entries, bool)
            or max_entries < 1
        ):
            raise ValueError("max_entries must be a positive integer or None")
        self.max_entries = max_entries
        self.transactions: dict[tuple[int, int, int], Transaction] = {}

    def admit(self, descriptor: Descriptor) -> Transaction:
        """Return existing record for identical identity, or admit a new one."""
        existing = self.transactions.get(descriptor.key)
        if existing is not None:
            if existing.descriptor != descriptor:
                raise InvalidInput("transaction identity conflicts with descriptor")
            return existing

        if self.max_entries is not None and len(self.transactions) >= self.max_entries:
            raise CapacityExceeded("registry full; no retained record was evicted")
        transaction = Transaction(descriptor=descriptor)
        self.transactions[descriptor.key] = transaction
        return transaction

    def complete(self, key: tuple[int, int, int], result: Any) -> Transaction:
        tx = self._get(key)
        if tx.status == "completed":
            return tx
        if tx.status != "pending":
            raise InvalidInput("only a pending transaction can complete")
        if (
            any(marker not in tx.samples for marker in tx.descriptor.sample_plan)
            or any(marker not in tx.commits for marker in tx.descriptor.commit_plan)
        ):
            raise Blocked("transaction still has declared markers pending")
        tx.status = "completed"
        tx.terminal_result = ("completed", result)
        return tx

    def cancel(self, key: tuple[int, int, int], reason: str) -> Transaction:
        tx = self._get(key)
        if tx.status == "cancelled":
            return tx
        if tx.status != "pending":
            raise InvalidInput("only a pending transaction can be cancelled")
        tx.status = "cancelled"
        tx.terminal_result = ("cancelled", reason)
        return tx

    def fail(self, key: tuple[int, int, int], reason: str) -> Transaction:
        tx = self._get(key)
        if tx.status == "failed":
            return tx
        if tx.status != "pending":
            raise InvalidInput("only a pending transaction can fail")
        tx.status = "failed"
        tx.failure = reason
        tx.failure_history.append(reason)
        return tx

    def recover_marker(
        self,
        key: tuple[int, int, int],
        owner: int,
        stream: str,
        marker_id: int,
        closure: Callable[[], Any],
    ) -> MarkerReceipt:
        """Explicit owner command; resumes the first pending marker in either stream."""
        tx = self._get(key)
        if owner != tx.descriptor.owner or tx.status != "failed":
            raise InvalidInput("recovery requires failed state and owning caller")
        if stream == "sample":
            plan, records = tx.descriptor.sample_plan, tx.samples
        elif stream == "commit":
            plan, records = tx.descriptor.commit_plan, tx.commits
        else:
            raise InvalidInput("unknown marker stream")
        if marker_id not in plan:
            raise InvalidInput("marker is not declared by this descriptor")
        if marker_id in records:
            raise InvalidInput("recovery marker has already been applied")
        next_pending = next((item for item in plan if item not in records), None)
        if marker_id != next_pending:
            raise OutOfOrder(
                f"{stream} marker {marker_id} is not next pending marker {next_pending}"
            )

        tx.status = "pending"
        tx.failure = None
        try:
            return tx.apply_marker(stream, marker_id, closure)
        except Exception as exc:
            tx.status = "failed"
            tx.failure = str(exc)
            tx.failure_history.append(str(exc))
            raise

    def recover_sample(
        self,
        key: tuple[int, int, int],
        owner: int,
        marker_id: int,
        closure: Callable[[], Any],
    ) -> MarkerReceipt:
        return self.recover_marker(key, owner, "sample", marker_id, closure)

    def snapshot(self) -> dict[str, Any]:
        return {
            "version": self.SNAPSHOT_VERSION,
            "max_entries": self.max_entries,
            "transactions": deepcopy(self.transactions),
        }

    @classmethod
    def restore(cls, snapshot: dict[str, Any]) -> "AdapterModel":
        if snapshot.get("version") != cls.SNAPSHOT_VERSION:
            raise InvalidInput("unsupported snapshot version")
        transactions = snapshot.get("transactions")
        if not isinstance(transactions, dict):
            raise InvalidInput("invalid transaction registry")
        try:
            restored = cls(snapshot.get("max_entries"))
        except (TypeError, ValueError) as exc:
            raise InvalidInput("invalid snapshot registry capacity") from exc
        for key, tx in transactions.items():
            if not isinstance(tx, Transaction) or key != tx.descriptor.key:
                raise InvalidInput("snapshot identity mismatch")
            if tx.status not in {"pending", "completed", "cancelled", "failed"}:
                raise InvalidInput("invalid transaction state")
            for stream, plan, records in (
                ("sample", tx.descriptor.sample_plan, tx.samples),
                ("commit", tx.descriptor.commit_plan, tx.commits),
            ):
                expected_prefix = []
                for marker in plan:
                    if marker not in records:
                        break
                    expected_prefix.append(marker)
                if list(records) != expected_prefix:
                    raise InvalidInput(f"snapshot has non-prefix {stream} markers")
                if any(
                    not isinstance(receipt, MarkerReceipt) or receipt.marker_id != marker
                    for marker, receipt in records.items()
                ):
                    raise InvalidInput(f"snapshot has invalid {stream} receipt identity")
            expected_effects = [
                (marker, tx.commits[marker].value)
                for marker in tx.descriptor.commit_plan
                if marker in tx.commits
            ]
            if tx.effects != expected_effects:
                raise InvalidInput("snapshot commit receipts and effect ledger diverge")
            if tx.status == "completed" and (
                tx.terminal_result is None or tx.failure is not None
                or any(marker not in tx.samples for marker in tx.descriptor.sample_plan)
                or any(marker not in tx.commits for marker in tx.descriptor.commit_plan)
            ):
                raise InvalidInput("completed snapshot has pending markers or invalid terminal state")
            if tx.status == "cancelled" and (
                tx.terminal_result is None or tx.failure is not None
            ):
                raise InvalidInput("cancelled snapshot has invalid terminal state")
            if tx.status == "failed" and (
                tx.terminal_result is not None or not tx.failure
                or not tx.failure_history
            ):
                raise InvalidInput("failed snapshot lacks failure identity")
            if tx.status == "pending" and (
                tx.terminal_result is not None or tx.failure is not None
            ):
                raise InvalidInput("pending snapshot contains terminal/failure state")
            restored.transactions[key] = deepcopy(tx)
        if restored.max_entries is not None and len(restored.transactions) > restored.max_entries:
            raise InvalidInput("snapshot exceeds declared capacity")
        return restored

    def digest(self) -> str:
        """Canonical digest used to prove rejected calls did not mutate state."""
        rows = []
        for key in sorted(self.transactions):
            tx = self.transactions[key]
            rows.append({
                "key": key,
                "descriptor": asdict(tx.descriptor),
                "status": tx.status,
                "samples": [(k, asdict(v)) for k, v in tx.samples.items()],
                "commits": [(k, asdict(v)) for k, v in tx.commits.items()],
                "effects": tx.effects,
                "terminal_result": tx.terminal_result,
                "failure": tx.failure,
                "failure_history": tx.failure_history,
            })
        payload = json.dumps(
            {"max_entries": self.max_entries, "transactions": rows},
            sort_keys=True, separators=(",", ":"), default=repr,
        ).encode("utf-8")
        return hashlib.sha256(payload).hexdigest()

    def _get(self, key: tuple[int, int, int]) -> Transaction:
        try:
            return self.transactions[key]
        except KeyError as exc:
            raise InvalidInput("unknown transaction identity") from exc
