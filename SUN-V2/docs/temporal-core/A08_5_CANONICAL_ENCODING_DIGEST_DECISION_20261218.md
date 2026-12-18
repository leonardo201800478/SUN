# BUS-A08 A08-5 — canonical encoding and digest decision

**Date:** 2026-12-18
**Status:** ACCEPTED BY OWNER — IMPLEMENTATION IN PROGRESS
**Gate:** G2 PARTIAL/OPEN
**Base SHA:** `a97015be39181652b39b723e68967bc09a0cdc2e`
**Predecessors:** A08-1, A08-2, A08-3 and A08-4 merged; see the BUS-A08 architecture ADR and A08-4 implementation decision.
**Scope:** specify a versioned, deterministic byte representation for an A08-3 candidate plus its A08-4 deadline-preflight report, and propose a digest algorithm. This document adds no Rust API, dependency, digest issuer, ledger, or watermark publication.

## 1. Decision boundary

A08-5 is a content-identity layer only.

The digest identifies the exact candidate and the exact A08-4 diagnostic view encoded below. It does **not**:

- authenticate a `ClosureEvidenceId` or the source it locates;
- prove that a participant owner told the truth or actually closed its obligations;
- resolve the contents of `CausalScopeReference`;
- prove that the DeadlineBook is the complete inventory of machine obligations;
- authorize construction or publication of `VerifiedWatermark`;
- provide a signature, MAC, token, or trust boundary;
- replace the serial re-preflight required by A08-6;
- establish snapshot/restore continuity under BUS-A06/G5.

The production participant registry remains empty. Synthetic fixtures are the only valid current test inputs. Production W remains absent/UNKNOWN and dependent operations remain `BlockUnresolved`.

## 2. Accepted hash decision

**Accepted decision: SHA-256, full 256-bit output (32 bytes), as specified by NIST FIPS 180-4.**

Rationale:

1. SHA-256 is a standardized, widely implemented fixed-output digest with a stable cross-platform definition; this is a provenance/content fingerprint, not a password or key-derivation use.
2. A 32-byte result is already the width used by existing coordinator provenance fields, avoiding truncation or a new digest-width convention.
3. It is available through the RustCrypto `sha2` crate without implementing cryptographic primitives in SUN.
4. A08-5 has no measured throughput requirement that justifies selecting a less ubiquitous or more complex alternative. Hash performance is not a reason to widen scope.

**Proposed Rust dependency after acceptance:** `sha2 = { version = "=0.11.3", default-features = false }`. The pinned project toolchain is Rust 1.100.1; `sha2` 0.11.3 declares Rust 1.88 as its minimum. The dependency and lockfile are deliberately not changed in this design-only PR.

References:
- NIST FIPS 180-4, Secure Hash Standard: https://csrc.nist.gov/pubs/fips/180-4/upd1/final
- RustCrypto `sha2` 0.11.3 API and release metadata: https://docs.rs/crate/sha2/0.11.3

SHA-256 was explicitly accepted by the responsible owner in this conversation on 2026-12-18, in response to the request to proceed with A08-5. The accepted choice is SHA-256 via the exact pinned RustCrypto `sha2` 0.11.3 dependency.

## 3. Canonical encoding v1

The proposed preimage is a binary format. It is not JSON, Rust debug output, serde output, a memory image, or a platform-native structure.

### 3.1 Global rules

- Domain-separation prefix is the exact byte sequence:

  `53 55 4e 00 42 55 53 2d 41 30 38 00 57 41 54 45 52 4d 41 52 4b 2d 43 4c 4f 53 55 52 45 00`

  This is ASCII `SUN\0BUS-A08\0WATERMARK-CLOSURE\0`; it is fixed and has no length prefix.
- Next is encoding version `u16` big-endian, currently `0x0001`.
- Next is hash-algorithm identifier `u8`: `0x01 = SHA-256`. This byte is part of the preimage and prevents an algorithm switch from silently sharing the same encoding identity.
- All integers are unsigned, fixed-width, big-endian. No native-endian encoding is permitted.
- Every string is exact UTF-8 bytes prefixed by its byte length as `u32` big-endian. No case folding, trimming, locale processing, Unicode normalization, or terminator is added. Existing constructors reject empty identifiers; the encoder must reject a length that does not fit `u32`.
- Collection counts are `u32` big-endian. A count that does not fit `u32` is an encoding error, never truncation.
- Optional values use an explicit one-byte tag: `0x00 = None`; `0x01 = Some`, followed by the value.
- Boolean values use `0x00 = false` and `0x01 = true`; all other values are invalid.
- Enum tags are assigned explicitly below. Rust discriminant layout, declaration order, `Debug`, and `Hash` output are never serialized.
- Any unsupported enum value, invalid ordering, duplicate identity, metadata mismatch, or overflow returns an error before a digest is returned.
- No wall clock, process ID, address, pointer, allocation order, thread ID, locale, host endianness, or unordered-map iteration enters the encoding.

### 3.2 Candidate section — fixed field order

The candidate section is encoded in this exact order:

1. Profile ID: length-prefixed UTF-8.
2. Profile revision: `u32`.
3. Contract version: `u32`.
4. Common timeline ID: length-prefixed UTF-8.
5. Watermark manifest version: `u32`.
6. Manifest disposition: `u8`, `0x01 = Complete`. An unresolved or empty required manifest cannot produce an A08-3 candidate and is not encodable.
7. Causal-scope ID: length-prefixed UTF-8.
8. Causal-scope revision: `u32`.
9. Causal-scope disposition: `u8`, `0x01 = Declared`. `Unresolved` cannot produce a validated candidate.
10. Target: `MachineTime::ticks()` as `u128`.
11. Closure count: `u32`.
12. For each closure, strictly ascending by numeric `ParticipantId::get()`:
    - participant ID: `u64`;
    - `ClosureEvidenceId::as_str()`: length-prefixed UTF-8.

A08-3 already guarantees exactly one closure for each declared participant and sorts the candidate by `ParticipantId`. The encoder must still validate strict ascending order and reject duplicates rather than trusting an arbitrary caller-provided slice. The manifest participant set is represented by the exact one-to-one closure set; it is not serialized a second time.

### 3.3 A08-4 preflight section

The encoder accepts both the candidate and the corresponding `WatermarkClosurePreflightReport`. Before writing bytes it must require exact equality of:

- report profile and candidate profile;
- report timeline and candidate timeline;
- report target and candidate target;
- report participant count and candidate participant count.

A mismatch returns `InvalidInput`. The report metadata is not duplicated in the byte stream because it is already bound by the candidate section and is validated before encoding.

Then encode:

1. Deadline blocker count: `u32`.
2. Each blocker in strictly ascending `(owner, id, generation)` order:
   - owner: `u64`;
   - deadline ID: `u64`;
   - generation: `u64`;
   - deadline common-time coordinate: `u128`;
   - registration microstep: `u32`;
   - commutative flag: `u8` boolean;
   - status: `u8`, with stable values:
     - `0x01 = Scheduled`
     - `0x02 = CancelPending`
     - `0x03 = Claimed`
     - `0x04 = Dispatched`
     - `0x05 = Failed`
   - failure code: optional `u16`, using the global option-tag rule.

Only the five statuses that A08-4 classifies as blockers are encodable in this section. A terminal or unknown status is an encoding error. The A08-4 report is already ordered by stable deadline identity; the encoder validates this order and does not sort a malformed report silently.

A zero blocker count encodes a clear **deadline guard only**. A non-zero blocker count encodes a blocked diagnostic report. A digest may be computed for either report for diagnostic identity; neither digest is publication authority.

### 3.4 Deliberate exclusions and evidence limits

The encoded preflight section is exactly the A08-4 report, not a serialization of the entire DeadlineBook. It includes the identity, descriptor and blocking lifecycle status exposed by `DeadlineView`. It does not include non-blocking terminal records or the internal cancellation-request timestamp/microstep, which A08-4 does not expose. A blocked report cannot authorize publication; A08-6 must rerun the authoritative preflight and recompute the digest in its serial operation.

The closure section contains evidence **locators**, not evidence contents or signatures. The causal-scope section contains a versioned **reference**, not the dependency graph contents. Those omissions are intentional and must not be described as authentication or proof.

The digest therefore binds:
- exact profile/revision/contract and timeline identity;
- manifest and causal-scope reference versions;
- exact target;
- participant identities and evidence locators;
- exact A08-4 deadline-blocker diagnostic view.

It does not bind obligations that no current participant attestation or A08-4 report exposes. Such obligations remain the responsibility of their owner and can still block closure. No complete machine-wide causal closure is inferred from a clear digest.

## 4. Digest definition

After successful validation and encoding:

`digest = SHA256(canonical_bytes_v1)`

The digest is exactly 32 bytes. If rendered for diagnostics, use 64 lowercase hexadecimal characters. Hex text is a display form only; the canonical preimage and digest value are byte arrays.

The digest type, if introduced, must have private fields and no public constructor from arbitrary bytes. A computed digest remains a value, not a capability. No API named `is_verified`, `can_publish`, or equivalent may be derived from digest presence or equality.

## 5. Reference vectors

The following fixtures are synthetic and do not describe SMS hardware.

Common candidate fields:

- profile ID `fixture.sms`, revision 7, contract 22;
- timeline `fixture.timeline`;
- manifest version 1, Complete;
- causal scope `fixture.scope`, revision 3, Declared;
- target 123 ticks;
- closures `(participant 11, evidence fixture:closure:11)` and `(participant 29, evidence fixture:closure:29)`.

The vectors were independently generated with Python standard-library `hashlib.sha256`; the Rust implementation and Windows/Linux CI tests are **not yet implemented or run**.

### 5.1 Clear deadline guard

No deadline blockers.

- Canonical byte length: 187.
- Canonical bytes (hex):

```text
53554e004255532d4130380057415445524d41524b2d434c4f53555245000001010000000b666978747572652e736d73000000070000001600000010666978747572652e74696d656c696e6500000001010000000d666978747572652e73636f706500000003010000000000000000000000000000007b00000002000000000000000b00000012666978747572653a636c6f737572653a3131000000000000001d00000012666978747572653a636c6f737572653a323900000000
```

- SHA-256:

`c2bbf8802777ceb69464109e7f981fb4fb270df0701c9e1b45ae31a6faea630c`

### 5.2 Blocked deadline guard

One synthetic blocker: owner 7, deadline ID 3, generation 2, deadline 120 ticks, microstep 4, non-commutative, `Scheduled`, no failure code.

- Canonical byte length: 234.
- Canonical bytes (hex):

```text
53554e004255532d4130380057415445524d41524b2d434c4f53555245000001010000000b666978747572652e736d73000000070000001600000010666978747572652e74696d656c696e6500000001010000000d666978747572652e73636f706500000003010000000000000000000000000000007b00000002000000000000000b00000012666978747572653a636c6f737572653a3131000000000000001d00000012666978747572653a636c6f737572653a3239000000010000000000000007000000000000000300000000000000020000000000000000000000000000007800000004000100
```

- SHA-256:

`04083ce430f7c9575bb054c2865b37f05986e80a29b518b171403a6b7e450b4d`

### 5.3 Hash primitive sanity vector

The SHA-256 implementation must also pass the standard known-answer test:

- input UTF-8 bytes: `abc`;
- digest: `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`.

This checks the primitive separately from the SUN-specific canonical encoder.

## 6. Required implementation and cross-platform tests

The subsequent A08-5 implementation PR must add Rust tests for:

1. Exact byte-for-byte equality with both canonical reference vectors above.
2. Exact 32-byte SHA-256 equality with both reference digests above.
3. SHA-256 known-answer test for `abc`.
4. Permuting input closure order before A08-3 composition produces identical canonical bytes and digest.
5. Changing each encoded identity field, revision, target, participant, evidence locator, blocker identity, deadline coordinate, microstep, commutative flag, status or failure code changes canonical bytes.
6. A clear preflight and a blocked preflight produce distinct bytes/digests.
7. Candidate/report profile, timeline, target or participant-count mismatch returns an error and no digest.
8. Non-strict closure/blocker order, duplicate IDs, unsupported status, invalid boolean/option tags in any decoder (if a decoder is added), string/count overflow and allocation failure fail closed.
9. Encoding never depends on native endianness, pointer width, locale, hash-map iteration or platform.
10. The same fixed fixtures produce byte-identical preimages and digest on Windows x64 and Linux CI.

No decoder is required for A08-5; if a decoder is added later, it must reject unknown versions, tags, trailing bytes, non-canonical order, overflow and truncated fields. The format is currently encode-only.

## 7. A08-6 integration constraints

A08-6 must not treat a stored digest or an earlier A08-4 report as reusable authorization. Under the single serial coordinator authority, it must:

1. validate the exact candidate;
2. rerun A08-4 against the current DeadlineBook;
3. validate all other owner/effect obligations required by the accepted lifecycle;
4. encode and hash the resulting exact candidate/report pair;
5. perform the indivisible ledger publication only after all validation succeeds.

Any failure preserves the prior W and all lifecycle state. Equal numeric W with newly admitted obligations must still be revalidated. BUS-A06/G5 snapshot/restore remains a separate gate.

## 8. Acceptance and implementation sequence

Owner acceptance record (2026-12-18): the responsible owner instructed “prossiga com a A08-5” immediately after being asked to accept SHA-256 and the exact binary v1 format. This is recorded as acceptance of all three decision points:

1. SHA-256 is accepted as the A08-5 digest algorithm.
2. Binary canonical encoding v1 field order, tags, widths, UTF-8 treatment and exclusions are accepted.
3. The digest identifies only the A08-3 candidate plus its A08-4 report; it is not evidence authentication or closure authority.

Implementation must use the pinned RustCrypto dependency, update `SUN-V2/Cargo.lock` using Cargo, add the tests above, and run applicable Windows x64 fmt, Clippy `-D warnings`, workspace tests, Release, change-impact, documentation hygiene and R3 exact-source checks. Linux/Windows byte-equivalence must be demonstrated by CI. Do not merge implementation on partial or SKIPPED checks.

**Until implementation is validated and merged:** A08-5 is ACCEPTED BY OWNER but its runtime implementation remains IN PROGRESS; A08-6 is not authorized to consume a digest; W remains absent/UNKNOWN; production I/O remains `BlockUnresolved`; G2 remains PARTIAL/OPEN.

## 9. Evidence classification

- **FACT (code):** A08-3 candidate binds profile/revision/contract, timeline, manifest version, causal-scope reference, target and sorted closure locators.
- **FACT (code):** A08-4 report binds candidate profile/timeline/target/participant count and returns stable-identity-ordered deadline blockers.
- **FACT (code):** `ClosureEvidenceId` is a non-empty locator only; it is not an authenticated digest or signature.
- **FACT (code):** the project toolchain is pinned to Rust 1.100.1.
- **OBSERVATION (reference generation):** the two fixture preimages and SHA-256 values above were generated independently using Python `hashlib`; no Rust or CI equivalence claim is made yet.
- **FACT (owner decision, 2026-12-18):** SHA-256 and the v1 canonical field layout were accepted by the responsible owner.
- **UNKNOWN:** real SMS participant set, causal-scope contents, production closure issuers, all external obligations and BUS-A06 snapshot continuity remain unresolved.
