# CHRONOS R2 reference oracle — Python verification artifact


> **ATUALIZAÇÃO VIGENTE — 2026-12-08:** R0 APROVADO; R1 v0.3.22 APROVADO / CLOSED no blob normativo `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`. PR #1617 HEAD `c4c4c39405cdcbe1f8ade153013774d405bdacbf`, CI #48177150417 SUCCESS: R2 425/425, 83/83 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26. PR #1626 candidato de continuidade RestoreRegistry, HEAD de código `6b143368ade5d9cbd94b73497b5ca0d51693fe04`, CI #48182157412 SUCCESS: R2 427/427, 85/85 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26. Ambos os resultados estão vinculados aos SHAs exatos citados; esta sincronização documental requer CI no novo HEAD. R2-RA-009 está CI-VALIDATED, revisão adversarial independente pendente. AUD-005 OWNER-RATIFIED: R2 é o único oracle independente; R2-B é derivado e excluído da equivalência diferencial integral. R2 continua BLOCKED / NÃO APROVADO.


This directory contains an independent, test-only reference model for R2.

## Current gate status (2026-12-08)

> Audit brief refreshed for the cumulative live candidate in PRs #1617 + #1626; reviewers must resolve the current PR #1626 HEAD and exact-head CI at review time.

- **R1:** v0.3.22 is **APPROVED / CLOSED** on normative blob `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`, by explicit owner decision on 08/12/2026 and independent PASS for R1-EXIT-01/02/03.
- **R2:** **BLOCKED / NOT APPROVED.** PR #1617 HEAD `c4c4c39405cdcbe1f8ade153013774d405bdacbf`, CI #48177150417 SUCCESS: R2 425/425, 83/83 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26. PR #1626 (stacked) código HEAD `6b143368ade5d9cbd94b73497b5ca0d51693fe04`, CI #48182157412 SUCCESS: R2 427/427, 85/85 mutantes KILLED; P_d/H_d 62/62; R2-B derivado 411/411, 26/26. R2-RA-009 RestoreRegistry continuity/membership está validado por CI no SHA exato, mas aguarda revisão independente. Resultados CI não promovem gate. R2-B não é segundo oracle independente.
- **AUD-005:** differential T11/T12 snapshot/replay equivalence for R2-B remains outside the documented common projection; the scope decision is **OWNER-RATIFIED**: R2 is the sole independent oracle; R2-B is derived and excluded from full snapshot/replay differential equivalence. No parity claim is permitted for absent candidate fields. The retargeted primary R2 fixtures identify R1-0.3.22; R2-B remains on its historical R1-0.3.18 candidate. This is still NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE under AUD-005.
- **R2-RA-007:** `ReplayIdentity` now binds replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version and profile revision across admission and restored machine; `restore()` rejects a different replay_id. See [addendum](../../docs/temporal-core/R2_RA_007_REPLAY_IDENTITY_BINDING_2026-12-08.md) and [Issue #1624](https://github.com/leonardo201800478/SUN/issues/1624).
- **Independent audit / closeout:** pending. The current review-only Antigravity brief resolves the live PR #1626 HEAD at audit time and covers the cumulative #1617 + #1626 candidate. A successful CI is not an independent audit or gate approval.
- **PR #1606:** documentary synchronization merged at `56f16df03eb7a197e313a3d860bf1116137840b2`; CI #47995948769 validates its pre-merge documentation HEAD `e0ea4c7eca16186b28be44168cf845792aa56260`. R2 tests were SKIPPED in that run.
- **R3–R5:** NOT APPROVED in the current gate sequence.
- **Production:** no new production CHRONOS/V2 code before current R5 approval.
- This directory remains an independent, test-only oracle; it is not backend/runtime code. Historical counts below are not current validation evidence.


> Historical counts below describe earlier candidates. Every execution result must be bound to the exact repository HEAD and CI run recorded in the current audit addendum.

## Reproducible run

From this directory, run:

    python run_reference_tests.py

The pinned runner executes the unit suite in a deterministic seed-shuffled order, runs the full unittest suite against deliberate C<D boundary, C=D UNKNOWN, R2-T11 snapshot-integrity and T06/T12 admission mutants, and emits a JSON report. Set `R2_RESULT_PATH` to persist the JSON report as an artifact.

The runner records:
- Git repository HEAD SHA and clean-worktree status;
- deterministic test-order seed, executed test trace, first divergence and minimal reproducer when a test fails;
- deliberate mutation results, including target test, mutated source SHA-256 and first failing assertion;
- SHA-256 of every executable reference-model module, the runner and every discovered test module;
- Python version and platform;
- test-suite result.

For a plain unittest invocation (without the pinned evidence header; it runs the same test cases and does not depend on runner-specific process state):

    python -m unittest -v

No third-party dependencies are required. The model uses exact rational arithmetic and a full scan of obligations. It is intentionally not optimized and must not be imported by the Rust backend or desktop host.

## Declared test inventory (execution status must be bound to a SHA)

The table below is a historical inventory snapshot (345 tests / 17 modules) and is not the current execution count. The latest exact-head baseline before this branch is CI #48058902866 on `a6ea15bded08d5a7732a655bce405402c6cf1ff7`: R2 416/416 tests and 70/70 mutants KILLED. This branch adds three T11/T12 composition tests and two targeted replay-resume mutants. Therefore the expected candidate totals are **419 tests / 72 mutants**, pending exact-head CI; these expected totals are not a PASS claim. The suites remain test-only, use exact rational/integer coordinates, and do not import production CHRONOS/V2 code.

| Test module | Cases | R2 coverage |
|---|---:|---|
| `test_temporal_core.py` | 38 | T01–T04: monotonicity, complete participant sets, exact conversion, safe horizons, obligations, chunk invariance and structural validation |
| `test_deadlines.py` | 80 | T06 and deadline portions of T07/T14: publication/cancellation/claim races, generations, W/A(E), C/D ordering, explicit phase evidence, microsteps, permutation and delayed dispatch |
| `test_microsteps.py` | 5 | T14: finite same-instant obligation cycles, no-progress idempotence, child emission, exhaustion atomicity and UNKNOWN ordering |
| `test_causal.py` | 13 | T05 and T07: declared participants, observation/commit cutoffs, dependency closure/cycles, no speculative progress, same-instant dependency ordering and commutativity |
| `test_partial_order.py` | 6 | T07: phase evidence mismatch; exhaustive 120-permutation families for five commutative events, five non-commutative UNKNOWN events, five-event dependency chain and partial order with commutative siblings |
| `test_transaction.py` | 18 | T08: all transaction states, retry identity, sample/commit exactly-once, cancellation, partial failure and explicit recovery |
| `test_wait.py` | 11 | T09: automatic Z80 TW versus external/fixture WAIT, repeated sampling and UNKNOWN preservation |
| `test_irq.py` | 17 | T10: INT/NMI sample points, NMI falling edge, EI delay, acknowledge vector and independent device commit |
| `test_snapshot.py` | 64 | T11: deadline/transaction lifecycle snapshots; valid next-marker/progress states; pre-dispatch effects; IRQ acknowledge/vector/commit consistency; watermark closure; error metadata; compatibility and atomic restore |
| `test_replay.py` | 36 | T12: A(E), accepted sequence, logical ordering, profile participant contract, monotonic accepted timestamps, applied-log prefix/order, virtual-effect payload consistency, horizon invalidation/republication and deterministic replay |
| `test_z80_bridge_boundary_model.py` | 16 | Z80-INT-002B auxiliary model: safe horizon and pre-edge/endpoint obligations, tie sets, explicit resolution, same-edge release, stale grants, LateInput and fractional-edge rejection |
| `test_host.py` | 12 | T13: host queue, drain/drop, underrun/overrun, VSync, device recreation and integer-output chunk invariance |
| `test_resource.py` | 10 | T15: finite capacity, ResourceExhausted atomicity, exact reservation identity, partial effects and recovery |
| `test_atomicity.py` | 11 | T15: cross-subsystem error precedence, no-partial-mutation, LateInput, Indeterminate, UnsupportedSnapshot and IncompatibleSnapshot |
| `test_coordinator_conformance.py` | 1 | Coordinator shared vectors: cross-checks candidate advance semantics against the independent reference |
| `test_candidate_clock_vectors.py` | 2 | Candidate bridge: regenerates 96 exact clock/phase/future-edge vectors from the independent R2 oracle; not a new R2 semantic property |
| `test_candidate_clock_boundary_vectors.py` | 2 | Candidate boundary fixture integrity: regenerates nine exact u64/u128 edge and overflow vectors from the independent R2 Fraction model; not a new R2 semantic property |
| **Total** | **345** | Historical inventory only; do not use as the current test count. |






### Current branch delta — 2026-12-08

- New module: `replay_resume_reference.py`; it validates the restored T11 ReplayLog/cursor/effect prefix against the actual T12 admission state and reconstructs the replay cursor/effects from the snapshot.
- New module: `test_replay_snapshot_integration.py`; three tests cover actual `ReplayState` admission, T11 capture/restore, resuming the same `replay()` implementation from the restored suffix, forged cursor/log rejection, and idempotent completion.
- Two mutation targets discriminate a bridge that ignores the restored cursor and a bridge that ignores the restored consumed-effect ledger.
- Exact-head validation on `b85ef71dc86555ee54011957c3b5f54a95c65960`, CI #48079001769: **419/419 tests PASS, 72/72 mutants KILLED**, failures 0, errors 0 (Windows x64, Python 3.14.4). Rust workspace, PowerShell, V1 isolation, change-impact and documentation hygiene also PASS. R3, PSG and workflow validation were SKIPPED, not counted as PASS.

**Z80-INT-002B boundary-handshake auxiliary model (2026-12-03):** 16 tests distinguish reaching a temporal edge from granting CPU consumption of the T-state. They cover safe-horizon stops, pre-edge obligations, endpoint ties as an unordered set, partial/full resolution, same-edge release without double-advance, stale grants, LateInput and rejection of fractional edges. The model is independent Python using exact `Fraction`; it does not implement admission, global W, deadlines lifecycle, WAIT, IRQ/NMI, I/O, snapshot composition or production Rust. These cases are auxiliary evidence for the already implemented bridge handshake and do not reopen R3 or promote a gate.

**R2-T12 replay-log integrity extension (2026-12-03):** ten cases validate accepted-log consistency with profile participant contracts, monotonically nondecreasing accepted timestamps, deterministic same-time ordering for commutative/noncommutative inputs, monotonic incremental admission time, applied-ID accepted-log prefix/order and virtual-effect payload correspondence. Seven targeted replay mutants exercise the guards. The extension does not change R1 v0.3.18, the approved R2 closeout or production Rust/CHRONOS.

**R2-T11 snapshot-integrity extension (2026-12-03):** the 15 added cases reject malformed/impossible transaction lifecycle markers, CREATED progress that differs from its admission coordinate (while allowing a positive absolute admission coordinate), committed effects before dispatch, inconsistent IRQ acknowledge/vector/device-commit state, pending acknowledge effects crossing the watermark, and malformed optional error/marker metadata. Capture and forged-restore paths are tested for atomic rejection. The mutation runner copies the complete fixture directory (including committed CSV vectors), targets both `deadline_reference.py` and `snapshot_reference.py`, and executes the full suite for each mutant. A mutant is KILLED only when its named target fails by assertion and no test errors occur; a test error makes the result BLOCKED, not KILLED. Historical record for 2026-12-03: this extension did not alter R1 v0.3.18 or the then-existing R2 closeout; those approval records are not current gate status.

The dedicated runner records the repository HEAD, clean-worktree status, SHA-256 for each reference model/runner/test module, Python version, platform, seed, ordered test trace, first divergence, minimal reproducer and mutation outcomes. Its runner seed shuffles test execution order deterministically; property generators declare independent seeds (T01: `0xC0A05`; T02: integers 0–99). Seeded generated failures include the operation trace and a deterministic deletion-minimized partition state. The pinned runner is executed twice from the same checkout; CI also executes the exact `python -m unittest -v` command on Linux and Windows. A skipped Rust, Windows or hardware job is never reported as PASS.

**Previous validated baseline:** 251/251 passed CI #10751 on documentation HEAD `96e263ea8cf0c4b87ffd66ad870ba21c108c72de`. This baseline predates exhaustive five-event permutations, mutation checks, seeded JSON diagnostics, LF pinning and the Windows R2 runner. The historical 258-test candidate passed CI #46537611493 on SHA `4dec00ee00911655f41d7e9eb9695ebc375282f8`: Linux and Windows each reported 258/258, zero failures/errors, mutation PASS and clean worktrees. The two boundary-fixture tests and nine Rust boundary vectors passed in PR #1387, CI #46579877617, on integration HEAD `29ffb6357c421d54fe163035f482b6ebda4b81c6`: 261/261 R2 tests Linux/Windows, mutation PASS; Rust fmt/Clippy/tests/release Linux/Windows PASS. R3/workflow lint were SKIPPED. R2 gate approval is recorded in R2_CLOSEOUT and was published by PR #1283. R3 is CLOSED with no candidate selected; R4/R5 are CLOSED with accepted limitations. Production CHRONOS/V2 work is authorized after R5, subject to remaining implementation proofs, benchmarks and first integrated SMS validation.

**Earlier executed candidate:** 24 tests PASS in CI #10619 on Git SHA `a0c0782ff4d8e9886144b20bde36e42bcc6f1eff`, with oracle SHA-256 `160489b753575f0e7fcb12892eb58f7199a1dc5828c5bb4f13c266f557ba001a`, Python 3.14.4, Linux x86_64. This is historical evidence for that exact candidate only.

**Superseded historical execution:** 25 tests PASS in CI #10623 on Git SHA `a8cef1bcc39e284729a7a55fc16e27deb9fb4b22`. This result is retained only as historical evidence for that exact candidate; it is not the current candidate result. Oracle SHA-256 `de802612b198996cd6e888aa9fa8840596fa42ab8319aef0611b3841052a30b3`; runner SHA-256 `bb4798b3cc073b785a8c71e5796a24a595be0cc2ebf32501978bd5d23494bc77`; test module SHA-256 `b5a6ad833240b5f622ac313d98595bd17a079a51289dedf71c7d0f7bdd1f3d1e`. Python 3.14.4, Linux x86_64. Earlier 19-test results are also historical, unbound local evidence.

**Latest validated baseline before the P1/P2 corrections:** 75 tests PASS in CI #10673 on Git SHA `1e73d837afd25782f63b5b69965165e4cef166bc`, with worktree CLEAN. Oracle SHA-256 `41ee0d615996c8003c289eb113623873ecaa8b1a6e852a33a47f1510c354ccd1`; deadline model SHA-256 `27d1d859a77f976187cf8fad1eac8090e879a5a9eea71defe119b60a48a34498`; runner SHA-256 `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` SHA-256 `dec6b21314b2f3011fa0d701f99dbd6db3dd5fe86d3c922d35b4bbb2ba36681f`; `test_temporal_core.py` SHA-256 `ad4dbc4c7df135db34cea71cecbeae30149a1bca87f51ca7c5704b95212c8eef`. Python 3.14.4, Linux x86_64. Actionlint, documentation hygiene and quality gate passed; runtime Rust, Windows and hardware jobs were SKIPPED. This is the baseline for the next candidate, not evidence for the corrections.

**Previous executed candidate before the follow-up adversarial findings:** 80/80 tests PASS in CI #10678 on Git SHA `ff57ca2d2500906cbfefe3ca43d8b35745a5a97b`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45529329833) — **SUCCESS**. The pinned runner passed twice, and the exact documented `python -m unittest -v` command passed; worktree CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `701ca24e4f61bcb083504c87a079b72f0f034bd4b7abc5e3ec5fd9d176986265`; `deadline_reference.py` = `b92716d4b29e0e57846679b310ba1519f72685967308c6d16206b54c0ac0ef07`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `587f43e2dde2816f70b1e59b6f73ee8fdf828f4c9ecce79d5b50a1a0fd8d2c4b`; `test_temporal_core.py` = `fdbc70d9bd8dd79092b604bcb317d7f5af29205f73aa11a9b9ef9a6648730b55`. Actionlint, documentation patch hygiene and quality supervisor: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This is historical evidence for the exact SHA above, not the current candidate.

**Current executed candidate after the follow-up adversarial findings:** 89/89 tests PASS in CI #10681 on Git SHA `8c466dcaa1b5d5b4d6e9f076a03a1df9f0a2f2ab`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45530977080) — **SUCCESS**. The dedicated runner passed twice, the exact documented `python -m unittest -v` command passed, and the worktree was CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `d972005df827412bed74f0d1cc655e64fdad2aae3325f1f8842e4d4b5b531edb`; `deadline_reference.py` = `4a3999f3c0fa800a0feca4e35ffa5297e34a0eea0e6562014005f6b22496e942`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `fb33bda1923ca1d026fdb70a1c4a9ef11adb6a71b0fe8357a4ff2cc46a6ca9c7`; `test_temporal_core.py` = `c9fce1e6e3d247e9811d3a0c252066a91af8e81cc2ae2e08a32cf4a13ee03770`. Actionlint, documentation patch hygiene and Rust quality supervisor: PASS. Rust workspace regression, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 89 implemented cases only; it does not approve R2.


Superseded status note: see the current 251-test coverage table and CI #10748 above. Historical entries below remain evidence only for their exact earlier SHAs.


The runner sets `sys.dont_write_bytecode` before test discovery. CI invokes it twice from the same checkout and checks `git status --porcelain --untracked-files=all` between invocations; the second run must still begin with a clean worktree. CI also executes the exact documented `python -m unittest -v` command, removes only generated `__pycache__` directories, and verifies that the worktree is clean before the second pinned run. The test suite does not assert runner-specific process state.


**Current executed candidate — three adversarial findings and R1 watermark refinement:** CI #10688 on code/test HEAD `456be60c42bbfbe82ecc8bd4808dfc3ac7ecba86` ([run](https://github.com/leonardo201800478/SUN/actions/runs/45539509595)) — **SUCCESS**. CHRONOS R2: **93/93 PASS**; the pinned runner passed twice and the exact `python -m unittest -v` invocation passed; worktree CLEAN on both pinned runs. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `d972005df827412bed74f0d1cc655e64fdad2aae3325f1f8842e4d4b5b531edb`; `deadline_reference.py` = `7c792741f5b66113a1ce1b81fba0e82d62e72a871fb30475ba37fd5b5f1e6753`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `ad9609b39c41e24a97a7914eb5ed921520d12e43cf4b77d212ff55c91af67aca`; `test_temporal_core.py` = `c9fce1e6e3d247e9811d3a0c252066a91af8e81cc2ae2e08a32cf4a13ee03770`. Actionlint, documentation patch hygiene and Rust quality/unit regression: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 93 implemented cases only; it does not approve R2.

**Current executed candidate — preconstructed microstep bound:** CI #10684 on code/test HEAD `62480ce2502b3783d92c39d2afe91ea064ce8f65` ([run](https://github.com/leonardo201800478/SUN/actions/runs/45537064335)) — **SUCCESS**. CHRONOS R2: **90/90 PASS**; the pinned runner passed twice and the exact `python -m unittest -v` invocation passed; worktree CLEAN on both pinned runs. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `d972005df827412bed74f0d1cc655e64fdad2aae3325f1f8842e4d4b5b531edb`; `deadline_reference.py` = `30cbe9870750958752f2a2e7338bcfb523fa903aa8066f30aaffc93081fbd0c6`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `0d594b09a18af442b7cb142a85862eb8a8f459f45d4f6b8bd17592f65111b130`; `test_temporal_core.py` = `c9fce1e6e3d247e9811d3a0c252066a91af8e81cc2ae2e08a32cf4a13ee03770`. Actionlint, documentation patch hygiene and Rust quality/unit regression: PASS. Rust workspace, Windows, hardware and unrelated subsystem jobs: SKIPPED, not PASS. This evidence validates only the 90 implemented cases and does not approve R2.


**Validated current candidate:** cancellation admission requires the deadline owner in the declared and actual participant set; absent owner returns `Blocked` and A(E) is not computed from a partial maximum. A preconstructed pending cancellation at C=D with W absent or W<D returns `IndeterminateCausalOrder`; C=D with W>=D returns `LateInput`; C>D returns `LateInput`. Both arbitration and watermark closure reject these states before mutation/claim. `replace_deadline()` validates owner/identity/generation, next generation and monotonicity, exact timestamps, effect ID and boolean flags before cancellation admission; malformed descriptors return `InvalidInput` even when `cancel_at` is temporally late. The 93-case candidate passed CI #10688 on the SHA above.

**Current executed candidate — structural validation of the CHRONOS reference state:** 100/100 tests PASS in CI #10695 on code/test HEAD `4ebf3c53e45b39ccb49304f3aada7568d126b855`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45542860220) — **SUCCESS**. The dedicated R2 runner passed, the exact `python -m unittest -v` command passed, and the worktree was CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `55ce894271113f8bc2935c848b6266e4397e72d787085495407df81cc2fb8112`; `deadline_reference.py` = `3075a684d0dfcbec56cb261e46f61b492c4e53ab08a0a771b4dfa14e813df9bd`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `f1c77898bf153b2067fee2c4b517e553e6976635d58e0e4d8d8a5480ce8d934a`; `test_temporal_core.py` = `ceaab3edb24eb3537de0ad9b4541602acef84a82f656e9e756ffd05e9c137fcf`. Actionlint, documentation patch hygiene, and Rust quality/unit regression: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 100 implemented tests only; it does not approve R2.

**Current executed candidate — exact clock-input taxonomy and microstep descriptor validation:** 102/102 tests PASS in CI #10697 on code/test HEAD `30137c664df14054fc120bb94f06c73091f83f1a`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45543257291) — **SUCCESS**. The dedicated R2 runner passed, the exact `python -m unittest -v` command passed, and the worktree was CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `55ce894271113f8bc2935c848b6266e4397e72d787085495407df81cc2fb8112`; `deadline_reference.py` = `4280ce475c2d6f9f4f869ad74041dbef7031553891a16ef9d57df6537bce97fb`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `62a0b47b5829eabf71a46a7fdd5e015900ff4e833e8868dca5319e9b0598e631`; `test_temporal_core.py` = `ceaab3edb24eb3537de0ad9b4541602acef84a82f656e9e756ffd05e9c137fcf`. Actionlint, documentation patch hygiene, and Rust quality/unit regression: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 102 implemented tests only; it does not approve R2.

**Current executed candidate — lifecycle identity/generation validation:** 103/103 tests PASS in CI #10700 on code/test HEAD `9185bc15380768b3949855acb73c871d1770600d`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45543490140) — **SUCCESS**. The dedicated R2 runner passed, the exact `python -m unittest -v` command passed, and the worktree was CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `55ce894271113f8bc2935c848b6266e4397e72d787085495407df81cc2fb8112`; `deadline_reference.py` = `761c416aac7e2e78a1bce1f2846584c069bbe8132f07536c98a280106e790575`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `f34f81e23a74c2ac178221fd275422dc74fa02336047f22e8a91afbf79d5af9f`; `test_temporal_core.py` = `ceaab3edb24eb3537de0ad9b4541602acef84a82f656e9e756ffd05e9c137fcf`. Actionlint, documentation patch hygiene, and Rust quality/unit regression: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 103 implemented tests only; it does not approve R2.

**Current executed candidate — obligation and deadline lifecycle invariants:** 107/107 tests PASS in CI #10707 on code/test HEAD `b5b9ff66dc68e4556fe2ca30c68e5114badd6ead`; [CI run](https://github.com/leonardo201800478/SUN/actions/runs/45544103413) — **SUCCESS**. The dedicated R2 runner passed, the exact `python -m unittest -v` command passed, and the worktree was CLEAN. Environment: Python 3.14.4 / Linux x86_64. SHA-256: `chronos_reference.py` = `3e27b3d387b0af3fa30fd78626e8fd3cc00e1ef289e7b68192c5b3d838a494fb`; `deadline_reference.py` = `5126b383143a54878f9ac4b3164936eb9399314d670f36f68276c24a164d8987`; runner = `a22448b28fb8a37e033c17bcc0c47e4aa9c8997a9109dea1afee70f5a9019fa6`; `test_deadlines.py` = `1d56831aa763b2f120829cb6635863fa1abe1590ba55ccc19f97555c40767ff5`; `test_temporal_core.py` = `f71ad93dd1074c91e6420468f842f8c854b028b2af816862b4de026d7d4b9927`. Actionlint, documentation patch hygiene, and Rust quality/unit regression: PASS. Rust workspace, Windows and hardware-specific jobs: SKIPPED, not PASS. This execution validates the 107 implemented tests only; it does not approve R2.

## Current independent review and documentary closeout (2026-11-25)

The owner’s independent review was posted on PR #1283 at 2026-11-25 18:55 UTC against exact HEAD `ad8cbbe50a82334b8ee873351dda65b26459e239`. It reported no functional blocking finding and identified two P2 documentation issues: the stale R2 status header and stale closeout SHA/artifact attribution. The status header was corrected in commit `413a81d3bb6ec162e133a2ec78e9d78f05d0785b`; the closeout review/history and current evidence attribution were updated in subsequent commits. CI #10790 passed the exact reviewed code HEAD on Linux and Windows (256/256 each, mutation PASS, clean worktrees): https://github.com/leonardo201800478/SUN/actions/runs/45612059123. The README edit and later closeout edits are documentation-only follow-ups; their current branch HEAD still requires CI validation before merging. R2 owner approval is recorded in the conversation; do not begin production CHRONOS/V2 work before R5. R3, once the final documentation CI passes and PR #1283 merges, is limited to disposable prototypes and comparative benchmarks.


## Rust candidate bridge vectors

`clock_domain_vectors.py` generates `clock_domain_vectors.csv` from this independent oracle using `fractions.Fraction`. `test_candidate_clock_vectors.py` verifies that the committed fixture is exactly reproducible. The Rust `sun-chronos-time` integration test consumes the same CSV and checks candidate cycle counts, retained phase, future rational edge coordinates, and chunk invariance.

`clock_domain_boundary_vectors.py` generates `clock_domain_boundary_vectors.csv` using the R2 `ClockDomain` model and exact `Fraction` arithmetic. `test_candidate_clock_boundary_vectors.py` verifies fixture reproducibility. The Rust `r2_boundary_vectors.rs` integration test consumes the same boundary CSV and checks u128 maximum values, exact-fit/overflow cases, near-maximum fractional edges, and representability boundaries. Additional Rust unit tests cover accumulated-cycle overflow atomicity and rational comparison near the u64 cross-product limit.

The 96 regular vectors and nine boundary vectors are candidate-comparison evidence, not formal proof of every supported profile/session bound and not a new R2 gate approval.


## Boundary validation record (2026-12-01)

PR #1387 merged as `9d15b4494e8e73a27612fd6f69e8ee285e353db9`. CI #46579877617 validated the integration commit `29ffb6357c421d54fe163035f482b6ebda4b81c6`; all 261 R2 tests passed on Linux and Windows, deliberate mutation checks passed, and Rust fmt/Clippy/workspace tests/release builds passed on Linux and Windows. R3 and workflow-lint jobs were SKIPPED. The nine boundary vectors are candidate-comparison evidence only; they do not prove every session/profile bound or freeze a representation.


**Latest automated candidate evidence (2026-12-05):** CI #47527021757 on SHA `5fa3ee235b646b36cc5fab47a59c88de0f3e5b30` — deterministic runner 345/345 twice; plain unittest 345/345; 49/49 mutants KILLED; P_d/H_d 62/62; R2-B 384/384 and 23/23 mutants KILLED; `first_divergence=null`; worktree CLEAN. Environment Windows Server 2025 x64 / Python 3.14.4. R2 remains BLOCKED / NOT APPROVED pending independent adversarial review, formal closeout and explicit approval. R3/PSG/workflow validation SKIPPED; executable Linux suites NOT RUN.


## Historical candidate — AUD-005-R1 / AUD-003 (2026-12-05; superseded)

- Last validated predecessor at that time: SHA 464450ea9aa285503b2431db9f036775ce2d46ac, CI #47590977317 SUCCESS (R2 367/367; 55/55 mutants; P_d/H_d PASS; R2-B 384/384 and 23/23 mutants).
- Historical code/test candidate: SHA edc734fb3527908191499ce57947ad5d3ca326c1. It added exact ResourceLedger reservation/effect partition validation and assertion-specific expected_failure_fragment for all 56 mutants.
- At the time of this historical record, that candidate had not yet been validated. This status is retained for provenance only; it is not the current candidate or current CI status. See the current gate-status section above and the live PR #1626 for current candidate evidence.
- R2 remains BLOCKED / NOT APPROVED. The oracle is test-only; no production CHRONOS/V2 code is authorized before R5.
