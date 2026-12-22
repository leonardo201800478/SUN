# R3 FUP-01 — W05/R2-T06/T15 traceability matrix

**Status:** PARTIAL — traceability consolidation, not a gate approval
**Historical R3 baseline:** `98cd9e258ae463e32397a119d4d4e6a007346c22`
**Historical P-A/W05 evidence:** PR #1290 HEAD `14099bd8c83cad2d96133f694d9bece828d43f1e`, CI #46206302100 SUCCESS; prior incremental validations #46205127658 and #46205458818.
**Historical crosswalk snapshot:** PR #1296, CI [#46213397812](https://github.com/leonardo201800478/SUN/actions/runs/46213397812); Sections 1–13 retain that earlier evidence and its limitations.
**Current validation:** PR #1634, code/test HEAD `9b03993a1e70671fc0caba684dd974fc6ef95b38`, CI [#48303873664 SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/48303873664); R3 537/537 Linux/Windows, R2 419/419 Linux/Windows, R2-B 411/411 Linux/Windows. Current dispositions are in Sections 14–17.
**Scope:** W05 generation replacement, deadline publication/cancellation, arbitration, watermark interaction and generation fencing.

## 1. Interpretation

- **Direct:** same observable contract and expected transition/result are exercised.
- **Partial:** related behavior is tested, but the complete R2 precondition, state shape or validation boundary is not mirrored.
- **Absent:** no corresponding test was identified in the inspected R3 modules.
- **Out of scope:** belongs to another contract/subsystem and must not be forced into W05.
- P-D differential tests compare P-D with P-A, not independently with R2. Only explicitly named P-A `matches_r2` tests are direct P-A/R2 comparison points.
- Synthetic phase metadata and commutativity labels are not physical evidence. W06 remains UNKNOWN; W07 remains UNKNOWN/BLOCKED.
- Section 12 supersedes earlier partial assessments only for the named all-operations watermark fixtures; other R2-T06/R2-T15 gaps and non-comparable cases remain as classified.

## 2. R2-T06 — historical 80-entry matrix

The groups below preserve the 80-entry crosswalk snapshot that existed when this section was authored. The current approved R2 `test_deadlines.py` contains 93 methods; §14 reconciles the five retired identifiers and eighteen current methods absent from this historical table. Do not read the 80-entry heading as the current source inventory.

| R2-T06 slice and R2 tests | R3 correspondence | Assessment |
|---|---|---|
| **Publication/admission (19):** `future_deadline_is_owned_and_published`; `deadline_before_owner_progress_is_late`; `deadline_at_or_before_closed_watermark_is_late`; `publication_rejects_disagreeing_watermarks_without_mutation`; `same_instant_as_progress_requires_explicit_microstep`; `publication_at_owner_progress_with_open_watermark_requires_microstep`; `incomplete_participants_block_before_temporal_admission`; `owner_must_be_a_nonblank_participant`; `publication_rejects_duplicate_participant_identity`; `publication_rejects_empty_profile_without_mutation`; `identity_generation_must_increase_after_terminal_generation`; `publication_rejects_successor_while_prior_generation_is_scheduled`; `successor_publication_rejects_prior_cancel_pending_generation`; `direct_publication_enforces_finite_microstep_limit`; `publication_order_permutation_preserves_causal_claim_and_dispatch`; `preconstructed_book_enforces_microstep_limit_before_claiming`; `publication_rejects_non_exact_or_regressed_safe_horizon`; `publication_rejects_global_horizon_behind_watermark`; `deadline_admission_rejects_obligation_inconsistent_reference_state`. | P-A: `test_publication_rejects_global_horizon_behind_watermark_matches_r2`, `test_deadline_admission_rejects_inconsistent_obligations_matches_r2`, `test_future_publication_is_owned_and_exact`, `test_publication_before_owner_progress_is_late`, `test_publication_at_owner_progress_requires_microstep`, `test_publication_at_owner_progress_accepts_explicit_microstep`, `test_publication_at_closed_watermark_is_late`, `test_microstep_limit_is_finite_and_non_mutating`, `test_publication_with_rational_clock_offsets_matches_r2`, `test_sparse_many_instant_watermark_claims_preserve_r2_order`. P-D: `test_p_d_w05_safe_horizon_regression_matches_p_a_taxonomy`, `test_p_d_w05_incomplete_participants_and_watermark_mismatch_match_p_a`, `test_p_d_w05_unresolved_obligations_constrain_admission_frontier`, `test_p_d_w05_same_instant_microstep_order_and_budget_match_p_a`, `test_p_d_w05_publish_rejects_successor_while_prior_generation_is_scheduled`, `test_p_d_w05_publish_rejects_successor_while_prior_cancel_is_pending`, `test_p_d_w05_publication_rejects_blank_owner_and_duplicate_participants`, `test_p_d_w05_generation_must_increase_after_terminal_cancellation`, `test_p_d_w05_preconstructed_microstep_over_budget_is_rejected_atomically`, `test_p_d_w05_arbitration_rejects_orphan_and_owner_mismatched_cancellations`, `test_p_d_w05_malformed_expected_participant_container_is_rejected_atomically`, `test_p_d_w05_malformed_deadline_entries_are_rejected_atomically`, `test_p_d_w05_malformed_pending_cancellation_entries_are_rejected_atomically`, `test_p_d_w05_claim_dispatch_complete_lifecycle_matches_p_a`, `test_p_d_w05_unwatermarked_claim_cannot_dispatch_or_complete`, `test_p_d_w05_dispatched_generation_cannot_be_replaced_until_completed`, `test_p_d_w05_replaced_old_generation_is_stale_at_dispatch`, `test_p_d_w05_dispatch_and_completion_reject_invalid_descriptors_atomically`. | **Partial.** Validated P-A/P-D/R2 coverage includes admission, progress boundary, explicit microstep, closed W, rational publication conversion, direct budget, selected permutations, global-horizon rejection, inconsistent-obligation precedence, successor rejection while a prior generation is Scheduled or CancelPending, blank owner, duplicate participant identity, terminal-generation monotonicity, preconstructed-book microstep budget, orphan/owner-mismatched cancellation arbitration, malformed expected-participant containers, malformed deadline entries, malformed pending-cancellation entries, explicit `Claimed -> Dispatched -> Completed`, idempotent dispatch, rejection of unwatermarked dispatch, no replacement while Dispatched, stale-generation dispatch rejection, and invalid dispatch/completion descriptor rejection without mutation (earlier crosswalk snapshot SHA `4b05025d8a2ebc0b21052eccdada0f305154a696`). `publication_rejects_empty_profile_without_mutation` is **NOT COMPARABLE**: R2 has a profile field, while the P-A/P-D temporal contexts do not represent machine profile identity. The P-D contextual API is the comparable surface; bare low-level `publish()` remains a candidate-local primitive and its `Superseded` behavior is not projected as P-A/R2 equivalence. |
| **Cancellation frontier A(E) (13):** `cancel_frontier_includes_closed_watermark`; `cancel_frontier_includes_every_participant_progress`; `cancel_frontier_blocks_on_incomplete_participants`; `cancel_frontier_blocks_when_required_participant_set_is_empty`; `cancel_frontier_requires_owner_in_declared_and_present_participants`; `cancel_frontier_rejects_invalid_clock_conversion_without_mutation`; `non_exact_clock_coordinates_are_invalid_input_before_comparison`; `cancel_frontier_rejects_disagreeing_watermarks_without_mutation`; `cancel_resolves_frontier_before_claimed_lifecycle_status`; `cancel_frontier_accepts_exact_rational_participant_conversions`; `cancellation_rejects_non_exact_or_regressed_safe_horizon`; `cancellation_rejects_global_horizon_behind_watermark`; `cancellation_detects_known_horizon_violation_before_incomplete_block`. | P-A: `test_cancel_at_or_before_global_admission_frontier_is_late`, `test_cancel_blocks_when_declared_participant_is_missing`, `test_publication_with_rational_clock_offsets_matches_r2`, `test_cancel_frontier_empty_participant_contract_matches_r2`, `test_cancel_frontier_invalid_clock_conversion_matches_r2`, `test_cancel_frontier_watermark_mismatch_matches_r2`, `test_cancel_frontier_closed_watermark_matches_r2`, `test_cancel_frontier_requires_owner_declared_and_present_matches_r2`, `test_cancel_frontier_precedes_claimed_lifecycle_status_matches_r2`, `test_cancel_frontier_rejects_non_exact_coordinates_like_r2`, `test_cancel_frontier_accepts_exact_rational_participant_conversions_matches_r2`, `test_cancel_frontier_rejects_non_exact_or_regressed_horizon_matches_r2`, `test_cancellation_rejects_global_horizon_behind_watermark_matches_r2`, `test_known_horizon_violation_precedes_incomplete_participant_block_matches_r2`, `test_deadline_admission_rejects_inconsistent_obligations_matches_r2`. P-D: `test_p_d_w05_incomplete_participants_and_watermark_mismatch_match_p_a`, `test_p_d_w05_unresolved_obligations_constrain_admission_frontier`, `test_p_d_w05_cancel_owner_outside_participant_contract_is_blocked`, `test_p_d_w05_safe_horizon_regression_matches_p_a_taxonomy`. | **Partial.** A(E), missing/empty participants, invalid clock conversion, watermark disagreement, closed-watermark frontier, owner membership, frontier-before-lifecycle precedence, non-exact coordinates, exact rational cancellation conversion, global-horizon rejection and obligation precedence now have P-A/R2 differential coverage. Some malformed-book/lifecycle cases remain without one-to-one differential. |
| **C/D, cancellation and delayed arbitration (12):** `cancel_at_or_before_admission_frontier_is_late`; `cancel_at_deadline_without_causal_relation_is_indeterminate`; `cancel_at_deadline_uses_explicit_microstep_or_phase_order`; `cancel_admission_frontier_precedes_same_instant_microstep_order`; `cancellation_microstep_obeys_finite_book_limit`; `cancel_at_deadline_before_watermark_without_causal_relation_is_indeterminate`; `cancel_at_deadline_when_watermark_is_closed_is_late`; `cancel_before_deadline_but_after_watermark_closed_is_late`; `cancel_after_deadline_is_late_even_if_dispatch_is_delayed`; `preconstructed_pending_cancellation_must_precede_deadline`; `admitted_cancel_blocks_watermark_until_arbitrated`; `cancel_after_watermark_closed_does_not_suppress_claim`. | P-A: `test_cancellation_c_before_d_is_pending_until_arbitrated`, `test_cancel_at_d_without_causal_relation_is_indeterminate`, `test_cancel_at_d_phase_order_without_comparable_basis_is_indeterminate`, `test_cancel_at_d_phase_order_accepts_same_validated_basis`, `test_cancel_at_d_uses_explicit_microstep_order`, `test_cancel_at_or_before_global_admission_frontier_is_late`, `test_cancel_after_deadline_is_late_even_before_dispatch`, `test_watermark_blocks_until_admitted_cancel_is_arbitrated`. P-A additional direct R2 cases: `test_cancellation_microstep_limit_is_finite_and_non_mutating`, `test_preconstructed_pending_cancellation_after_deadline_is_rejected_like_r2`, `test_cancel_after_closed_watermark_does_not_suppress_claim_like_r2`, `test_cancel_frontier_closed_watermark_matches_r2`, `test_cancel_frontier_precedes_claimed_lifecycle_status_matches_r2`. P-D: `test_p_d_w05_pending_cancel_may_cross_c_but_not_deadline_d`, `test_p_d_w05_cancel_admission_and_same_instant_order_match_p_a`, `test_p_d_w05_admitted_cancel_must_be_arbitrated_before_watermark_matches_p_a`. Replayable fixtures: `test_w05_c_before_equal_after_deadline_and_watermark_arbitration`, `test_w05_watermark_may_pass_c_before_arbitration_but_not_d`. | **Partial; strongest W05 slice.** C<D pending, C=D UNKNOWN/explicit relation, A(E), delayed dispatch, W crossing C but not D, cancellation microstep exhaustion, preconstructed C>D cancellation rejection, cancellation after a matching closed W, closed-W frontier and frontier-before-lifecycle precedence now have direct P-A/R2 cases. Remaining malformed-book and all-operations lifecycle cases still lack one-to-one coverage. |
| **Generation/replacement (5):** `old_generation_cannot_dispatch_after_replacement`; `replacement_validates_new_descriptor_before_temporal_admission`; `replacement_rejects_new_generation_not_after_cancel_time`; `replacement_cancels_old_generation_and_publishes_new_atomically`; `rejected_replacement_does_not_cancel_original_generation`. | P-A: `test_duplicate_generation_is_invalid_without_mutation`, `test_generation_replacement_is_atomic_and_fences_old_generation`, `test_publish_cancel_arbitrate_republish_dispatch_complete_trace_matches_r2`. P-D: `test_p_d_w05_generation_replacement_is_atomic_and_fences_old_generation`, `test_p_d_w05_generation_replacement_rejects_invalid_cancellation_frontiers_atomically`, `test_p_d_w05_dispatched_generation_cannot_be_replaced_until_completed`, `test_p_d_w05_replaced_old_generation_is_stale_at_dispatch`. | **Direct** for atomic replacement/fencing, dispatched-generation protection, stale old-generation dispatch and rejected-frontier atomicity; **partial** for descriptor precedence and temporal admissibility. Terminal-generation monotonicity and every invalid descriptor subcase need explicit crosswalks. |
| **Watermark/arbitration integrity (3):** `close_watermark_rejects_deadline_equal_to_existing_watermark`; `close_watermark_rejects_scheduled_deadline_behind_existing_watermark`; `arbitration_rejects_orphan_and_owner_mismatched_cancellations`. | P-A: `test_noncommutative_unknown_tie_does_not_close_watermark`, `test_watermark_blocks_until_admitted_cancel_is_arbitrated`, `test_sparse_many_instant_watermark_claims_preserve_r2_order`, `test_close_watermark_rejects_scheduled_deadline_at_or_behind_existing_watermark_matches_r2`. P-D: `test_p_d_w05_admitted_cancel_must_be_arbitrated_before_watermark_matches_p_a`, `test_p_d_w05_close_watermark_rejects_scheduled_deadline_at_or_behind_existing_watermark_matches_p_a`. | **Partial.** A new exact crosswalk compares P-A directly with R2 and P-D with P-A for a preconstructed Scheduled deadline at D=W=5 and D=4<W=5 when attempting W=6; both return `InvalidInput`, preserve state and claim no events. This covers `close_watermark` for these two boundary cases only. Pending-cancel arbitration before W crossing D remains tested; orphan/owner-mismatched book validation and all-operations parity for equality remain open. |
| **Simultaneous ties/phase evidence (4):** `noncommutative_unknown_tie_does_not_close_watermark`; `commutative_tie_is_invariant_to_publication_and_dispatch_order`; `explicit_distinct_phase_orders_tie_without_insertion_precedence`; `same_phase_noncommutative_tie_remains_indeterminate`. | P-A: `test_unknown_simultaneous_groups_2_4_8_16_are_atomic_under_insertion_permutations`, `test_commutative_simultaneous_groups_2_4_8_16_have_identity_stable_claims`, `test_phase_ordered_simultaneous_groups_2_4_8_16_follow_declared_order`, `test_duplicate_phase_order_keeps_simultaneous_group_indeterminate`, `test_distinct_phase_evidence_in_same_validated_basis_is_comparable`, `test_different_phase_bases_remain_indeterminate_without_mutation`, `test_missing_phase_comparison_basis_is_indeterminate_without_mutation`, `test_equal_phase_values_remain_indeterminate_even_with_same_basis`. | **Partial.** Broader synthetic permutation/evidence controls exist. No result establishes a phase basis in SMS hardware; W06 remains UNKNOWN. |
| **Same-instant microsteps (6):** `same_instant_child_increments_microstep`; `same_instant_child_preserves_an_earlier_closed_watermark`; `same_instant_child_at_closed_watermark_is_late_without_mutation`; `distinct_microsteps_order_noncommutative_same_instant_events`; `microstep_limit_is_explicit_and_does_not_mutate`; `invalid_microstep_descriptors_are_invalid_input_without_exception`. | P-A: `test_cross_microstep_noncommutative_events_do_not_gain_order_from_level`, `test_microstep_limit_is_finite_and_non_mutating`. P-D: `test_p_d_w05_same_instant_microstep_order_and_budget_match_p_a`. | **Partial.** Cross-microstep non-inference and finite budget are tested; child emission, preservation of earlier W, closed-W rejection and malformed descriptor parity are not fully mapped. |
| **Structural validation (9):** `publication_rejects_non_clock_domain_before_reading_identity`; `publication_rejects_malformed_expected_participant_container`; `cancellation_rejects_non_clock_domain_before_reading_identity`; `cancellation_rejects_malformed_expected_participant_container`; `publication_rejects_non_deadline_book_without_dereference`; `cancellation_rejects_non_deadline_book_before_lookup`; `publication_rejects_malformed_deadline_entries`; `cancellation_rejects_malformed_pending_cancellation_entries`; `dispatch_and_completion_reject_invalid_identity_or_generation`. | P-A: `test_invalid_phase_comparison_basis_is_rejected_at_publication`, `test_missing_phase_comparison_basis_is_indeterminate_without_mutation`. P-D: `test_p_d_w05_invalid_cancellation_descriptors_match_p_a_without_mutation`, `test_p_d_w05_dispatch_and_completion_reject_invalid_descriptors_atomically`. | **Partial.** Selected malformed cancellation, dispatch and completion descriptors are now covered with atomic rejection. Non-clock-domain/profile and non-deadline-book wrapper types are not represented by P-D; the full malformed container/book/entry matrix remains incomplete. |
| **Lifecycle/active view (9):** `active_deadline_view_is_stable_and_excludes_cancelled`; `watermark_close_rejects_malformed_deadline_book`; `scheduled_deadline_behind_closed_watermark_is_rejected_by_all_operations`; `claimed_and_processed_deadlines_require_closed_watermark`; `microstep_rejects_non_deadline_book_before_reading_limit`; `publication_rejects_unhashable_domain_identity`; `book_rejects_older_active_generation_after_newer_generation_exists`; `admitted_predeadline_cancel_stays_suppressed_when_dispatcher_runs_later`; `postdeadline_cancel_cannot_suppress_claim_before_delayed_dispatch`. | P-A: `test_active_deadline_view_is_stable_and_excludes_terminal`, `test_dispatch_is_exactly_once_and_completion_requires_dispatch`, `test_generation_replacement_is_atomic_and_fences_old_generation`, `test_preconstructed_older_active_generation_rejected_on_close_and_dispatch_matches_r2`. P-D: `test_p_d_w05_claim_dispatch_complete_lifecycle_matches_p_a`, `test_p_d_w05_unwatermarked_claim_cannot_dispatch_or_complete`, `test_p_d_w05_dispatched_generation_cannot_be_replaced_until_completed`, `test_p_d_w05_replaced_old_generation_is_stale_at_dispatch`, `test_p_d_w05_admitted_cancel_must_be_arbitrated_before_watermark_matches_p_a`, `test_p_d_w05_preconstructed_older_active_generation_rejected_on_close_and_dispatch_matches_p_a`; replayable: `test_w05_c_before_equal_after_deadline_and_watermark_arbitration`. | **Partial.** The comparable lifecycle path has `close_watermark -> Claimed -> Dispatched -> Completed`; dispatch is exactly-once/idempotent, completion requires dispatch, and dispatched generations cannot be replaced. A preconstructed older-active-generation fixture now compares R2→P-A→P-D for `Scheduled`, `CancelPending`, `Claimed` and `Dispatched` while generation 2 exists: both `close_watermark` and `dispatch` return `InvalidInput`, preserve state and claim nothing. This covers only those statuses and operations. The unwatermarked `claim_next()` path remains candidate-local; Failed-state/partial-effect semantics, malformed-book invariants, unhashable participant identity and all-operations enforcement of W/lifecycle rules remain open. |

## 3. R2-T15 — W05-applicable subset

R2 `test_atomicity.py` currently contains eleven cross-subsystem cases. The following are relevant to W05; the remaining cases stay with their owning subsystem.

| R2-T15 test | W05 R3 correspondence | Assessment |
|---|---|---|
| `test_invalid_deadline_descriptor_precedes_retrograde_time_classification` | P-A: `test_invalid_owner_precedes_retrograde_time_classification_matches_r2`; P-D: `test_p_d_w05_invalid_owner_precedes_retrograde_time_classification_matches_p_a` | **Direct for this exact T15 case:** the blank-owner descriptor is invalid while its deadline is retrograde; P-A compares directly with R2 and P-D with P-A, forming R2→P-A→P-D. Both return `InvalidInput` without mutation. This does not establish precedence for every malformed descriptor or operation. |
| `test_missing_participant_blocks_before_partial_late_frontier` | P-A: `test_cancel_blocks_when_declared_participant_is_missing`; P-D: `test_p_d_w05_incomplete_participants_and_watermark_mismatch_match_p_a` | **Partial/direct for result class.** Full cross-subsystem state/frontier comparison is not established as byte-for-byte R2 differential. |
| `test_invalid_clock_conversion_is_indeterminate_before_late_input` | None in W05 | **Out of scope.** This R2 atomicity case exercises replay input acceptance, not deadline cancellation. |
| `test_retrograde_advance_and_internal_regression_have_distinct_results` | P-D: `test_p_d_w05_safe_horizon_regression_matches_p_a_taxonomy` | **Partial.** Safe-horizon regression is covered; general Advance is outside the W05 deadline slice. |
| `test_closed_watermark_rejects_equal_deadline_even_with_microstep` | P-A: `test_publication_at_closed_watermark_is_late` (uses `microstep=True`); P-D: `test_p_d_w05_closed_watermark_rejects_equal_deadline_even_with_microstep` | **Direct** for the combined closed-W/equal-D rejection with explicit microstep; P-D checks `LateInput`, non-mutation and normalized P-A/P-D state parity. Added on PR #1290 HEAD `f08302f`; CI #46204453045 SUCCESS. |
| `test_owner_progress_equal_deadline_without_microstep_is_indeterminate_on_open_cut` | P-A: `test_publication_at_owner_progress_requires_microstep`; P-D: `test_p_d_w05_owner_progress_equal_deadline_without_microstep_is_indeterminate_like_p_a` | **Direct for result class.** P-A compares directly with R2; P-D compares with P-A. Both preserve the open cut and reject the owner-progress equality without a microstep. |
| `test_cancel_after_irreversible_commit_is_late_without_rollback` | None in W05 | **Out of scope.** Transaction/irreversible-effect behavior belongs to transaction/ledger work, not deadline replacement. |
| `test_unknown_ack_window_has_no_snapshot_artifact_and_no_mutation` | None in W05 | **Out of scope.** Snapshot/IRQ acknowledge boundary (W09/T11), handled with FUP-04 limits. |
| `test_incompatible_snapshot_restore_does_not_partially_replace_active_state` | None in W05 | **Out of scope.** Snapshot restore atomicity (W09/T11). |
| `test_same_frontier_retry_is_idempotent_but_new_same_time_input_is_late` | None in W05 | **Out of scope.** This is replay-input idempotency/late-input behavior, not deadline cancellation retry. |
| `test_cross_subsystem_snapshot_restore_rejection_matrix_is_atomic` | None in W05 | **Out of scope.** Cross-subsystem snapshot/restore atomicity belongs to W09; it must not be folded into deadline generation/cancellation equivalence. |

R2 `test_resource.py` (10 cases) covers ResourceLedger capacity, reservation retry, exactly-once effect commit, partial failure and terminal recovery. These are W08/ResourceLedger concerns, not W05. R2 `test_transaction.py` (18 cases) covers TransactionBook identity, marker/sample/commit/recovery semantics; deadline generation replacement must not be inferred from transaction retry behavior.

## 4. Evidence and limits

- PR #1290 / CI #11283 at HEAD `a3a3704cec15dcc77b5a1d6f8caaf41f6d4210f9`: prior baseline, R3 283/283 Linux/Windows and P-A corpus 186/186 per OS.
- Follow-up tests HEAD `0ba1de3994e59e289be840e3a0b5535cdc22f34b`, CI #46174170146 SUCCESS: six W05 regressions; R3 suite 289 tests on Linux/Windows.
- Prior validated W05 successor-cancellation fix HEAD `ec74ea861f8a823d9495cbc6368e14d1e7d0a38c`, CI #46183529839 SUCCESS: R2 257/257 Linux and Windows; R3 302/302 Linux and Windows; corpus emission 202/202 per OS; canonical corpus 135 fixtures / 1,525 cuts (1,514 differential + 11 property), digest `4486046a13980e26e3e491bc7e5457cc52159dc5560230421fb9357f41b492b3`; replayable corpus 30 fixtures / 143 operations, digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`; Rust quality/unit regression PASS. Production/hardware-specific jobs SKIPPED.
- Candidate HEAD `3cd5d1dafc79e0a90e7549c1ec50eaa188983aad`, CI #46184104289 SUCCESS: R2 258/258 Linux and Windows; R3 305/305 Linux and Windows; corpus emission 202/202 per OS; canonical corpus 135 fixtures / 1,525 cuts (1,514 differential + 11 property), same digest `4486046a13980e26e3e491bc7e5457cc52159dc5560230421fb9357f41b492b3`; replayable corpus 30 fixtures / 143 operations, same digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`; Linux/Windows byte-equivalence PASS; R2 mutation checks PASS; Rust quality/unit regression PASS. Production/hardware-specific jobs SKIPPED.
- Previous candidate HEAD `b3d48edf2bd5601e5513ef709fb9b79d644d6577`, CI #46184619141 SUCCESS: R2 258/258 Linux and Windows; R3 307/307 Linux and Windows; corpus emission 202/202 per OS; canonical/replayable corpus equivalence PASS; R2 mutation checks and Rust quality/unit regression PASS. Jobs de produção/hardware SKIPPED.
- Previously validated HEAD `ba611c798755a2bd7c6d02f3d9b31effe47bf50c`, CI #46184815771 SUCCESS: R2 258/258 Linux and Windows; R3 310/310 Linux and Windows; corpus emission 202/202 per OS; canonical/replayable corpus equivalence PASS; R2 mutation checks and Rust quality/unit regression PASS. Jobs de produção/hardware SKIPPED.
- Previously validated HEAD `3f0bd208cacf6a135be0905b579a88de1903ce2b`, CI #46186515697 SUCCESS: R2 258/258 Linux and Windows; R3 314/314 Linux and Windows; corpus emission 202/202 per OS; canonical and replayable corpora byte-identical Linux/Windows; R2 mutation checks and Rust quality/unit regression PASS. Production/hardware jobs and Rust workspace regression SKIPPED.
- Latest HEAD `4b05025d8a2ebc0b21052eccdada0f305154a696`, CI #46186912606 SUCCESS: R2 258/258 Linux and Windows; R3 315/315 Linux and Windows; corpus emission 202/202 per OS; canonical/replayable corpora byte-identical Linux/Windows; R2 mutation checks and Rust quality/unit regression PASS. Production/hardware jobs, documentation patch hygiene and Rust workspace regression SKIPPED.
- Expanded W05 HEAD `572e64740409782ecf06fb0b58091c3ef13e8007`, CI #46174471762 SUCCESS: R3 suite 293 tests on Linux/Windows; R2 independent Linux and R2 Python Windows passed; canonical/replayable corpus Linux/Windows equivalence and Rust quality/unit regression passed. Linux canonical corpus: 129 fixtures / 1,508 cuts (1,497 differential + 11 property cuts); replayable corpus: 30 fixtures / 143 operations/cuts. Two divergent fixture IDs remain W06/W07 and are not promoted to resolved physical facts.
- Rational cancellation frontier HEAD `8ad22e3cdf8d4c97f4c557f061a9fd4e8f96013e`, CI #46175104624 SUCCESS: R3 suite 294 tests Linux/Windows; R2 independent Linux and R2 Python Windows passed; canonical/replayable corpus equivalence and Rust quality/unit regression passed. Linux canonical corpus: 130 fixtures / 1,510 cuts (1,499 differential + 11 property cuts); replayable corpus: 30 fixtures / 143 operations/cuts. Added direct P-A/R2 exact-rational cancellation conversion comparison.
- Global horizon and obligation precedence HEAD `80416f457478f0564ebd3a3d07f21c14648d7a8a`, CI #46176113812 SUCCESS: R3 suite 299 tests Linux/Windows; R2 independent 256/256 Linux and R2 Python 256/256 Windows; canonical/replayable corpus Linux/Windows equivalence; Rust quality/unit regression PASS. Rust workspace regression was SKIPPED because only Python prototype tests changed. Linux canonical corpus: 135 fixtures / 1,525 cuts (1,514 differential + 11 property cuts); replayable corpus: 30 fixtures / 143 operations/cuts. Added five direct P-A/R2 tests for safe-horizon regression, global horizon behind W, precedence before incomplete participant block, and inconsistent unresolved obligations.
- Suite totals are not a claim that all 80 R2-T06 cases have one-to-one R3 counterparts. The matrix explicitly identifies unmatched cases.
- R2 and R3 corpora remain independent. P-D/P-E differential imports P-A as comparator; it does not import R2 as runtime oracle.
- No physical timing evidence is added. W06 remains UNKNOWN; W07 remains UNKNOWN/BLOCKED.
- This matrix does not close FUP-01; it establishes the crosswalk and remaining gaps.

## 5. Smallest next actions

1. Add discriminating W05 tests only for absent T06 cases that belong to W05's observable contract; do not duplicate generic malformed-state tests without a W05-specific reason.
2. **Completed in PR #1290:** add the exact R2-T15 publication validation-precedence case against retrograde time, now crosswalked at row 40. The combined closed-watermark/microstep boundary is also covered.
3. Keep out-of-scope T15 cases under W08/W09/replay; do not expand W05 to absorb them.
4. Re-run Linux and Windows R3, R2 independent/Python, mutation checks and corpus byte-equivalence on the exact resulting SHA.
5. Keep FUP-01 PARTIAL until applicable gaps are covered or explicitly justified as non-comparable.


## 6. Lifecycle-state comparability boundary

The R2 and P-A deadline models expose the same lifecycle states: `Scheduled`, `CancelPending`, `Cancelled`, `Claimed`, `Dispatched`, `Completed` and `Failed`.

P-D now exposes `Scheduled`, `CancelPending`, `Cancelled`, `Superseded`, `Claimed`, `Dispatched` and `Completed`. The comparable lifecycle path is `close_watermark() -> Claimed -> dispatch_event() -> Dispatched -> complete() -> Completed`. Dispatch requires a closed watermark covering the event; repeated dispatch in `Dispatched` or `Completed` is idempotent. Completion before dispatch is rejected. A dispatched generation cannot be replaced until it reaches `Completed`; an older cancelled/replaced generation returns `StaleIgnored` at dispatch.

The exploratory `claim_next()` primitive still can claim without closing W. That result is deliberately candidate-local: `dispatch_event()` rejects such a claim with `InvariantViolation`, and `complete()` rejects it. Do not count `claim_next()` as the R2/P-A logical claim operation; the comparable claim is performed atomically by `close_watermark()`.

P-D does not expose a `Failed` deadline status. R2 and P-A do expose `Failed` as a terminal deadline status and include it in the closed-watermark validator, but their W05 deadline APIs do not provide a transition that marks a deadline Failed. Partial-effect and recovery semantics belong to the separate ResourceLedger/transaction/snapshot contracts. Therefore P-D cannot mirror the preconstructed `Failed`-status validation row; do not add a bare enum value and claim end-to-end failure/recovery equivalence.

Classification:
- `Dispatched`: **DIRECTLY COMPARABLE for the scheduler lifecycle transition**. P-D now requires a closed watermark, transitions only `Claimed -> Dispatched`, and treats retries idempotently. This does not prove physical effect/partial-commit equivalence.
- `Failed`: **NOT REPRESENTED** in P-D. R2/P-A terminal failure semantics, including any pending subeffects, are not covered by P-D lifecycle equivalence.
- `Superseded`: **P-D-specific** terminal record. The low-level `publish()` primitive can create it when replacing an older scheduled event. It has no direct R2/P-A status counterpart and must not silently be equated with `Cancelled`.
- Contextual publication rejects a successor while the prior generation remains `Scheduled`, `CancelPending`, `Claimed` or `Dispatched`; after `Completed`, a higher generation is admitted. The context-aware replacement operation remains the comparable path for cancellation/arbitration/republication.

These are prototype representation limits, not claims about physical SMS hardware. Whether P-D needs explicit dispatch/failure stages remains an R3 semantic comparison question; no production CHRONOS decision is implied.

## 7. Earlier validated candidate snapshot — 28/11/2026

- Candidate HEAD validated at that point: `4b05025d8a2ebc0b21052eccdada0f305154a696`; CI #46186912606 SUCCESS.
- P-D now has a differential lifecycle path matching P-A: closed-watermark claim, explicit dispatch, exactly-once/idempotent dispatch, completion only after dispatch, and rejection of dispatch after an unwatermarked candidate-local claim.
- Added generation-fencing cases: a `Dispatched` generation cannot be replaced before completion; after completion a successor can be published; an older cancelled/replaced generation returns `StaleIgnored` and cannot dispatch. Invalid identity/generation descriptors for dispatch and completion are rejected atomically.
- CI #46186912606: R2 258/258 Linux and Windows; R3 315/315 Linux and Windows; corpus emission 202/202 per OS; canonical/replayable corpus equivalence PASS; R2 mutation checks and Rust quality/unit regression PASS. Rust workspace, documentation patch hygiene and production/hardware jobs SKIPPED.
- FUP-01 remains PARTIAL. `Failed` status is NOT REPRESENTED in P-D; R2/P-A include it only as a terminal deadline status in validation, while W05 has no Failed transition. Partial-effect/recovery semantics remain owned by separate ResourceLedger/transaction/snapshot contracts. Unwatermarked `claim_next()` remains candidate-local; malformed-book/all-operations lifecycle invariants still need a deliberate crosswalk.


## 8. All-operations watermark invariant — 28/11/2026 (validation pending)

R2 test_claimed_and_processed_deadlines_require_closed_watermark establishes that Claimed, Dispatched, Completed and Failed records are invalid when the book has no closed watermark or when their deadline is beyond W. R2 returns InvariantViolation for both dispatch and completion against these preconstructed invalid states. R2 test_scheduled_deadline_behind_closed_watermark_is_rejected_by_all_operations separately requires all eight operations (publish, cancel, arbitrate, close W, dispatch, complete, replace and schedule microstep) to reject a Scheduled deadline at/behind W atomically.

Inspection found a P-D gap: _validate() enforced the Scheduled-at/behind-W rule, but did not globally enforce the corresponding Claimed/Dispatched/Completed lifecycle invariant. The dispatch-specific check covered only Claimed during dispatch; preconstructed Dispatched/Completed records could bypass the invariant through other operations and idempotent dispatch.

Candidate change on PR #1290 HEAD 6aff7eef55ca7aa9b35eca83e58f841512c7759b:
- _validate() now rejects Claimed, Dispatched and Completed records without W or beyond W.
- Validation result mapping preserves InvariantViolation separately from malformed-input InvalidInput across all ten P-D operation entry points using the shared validator.
- Differential test test_p_d_w05_claimed_and_processed_states_require_closed_watermark_on_every_operation covers preconstructed lifecycle states at W absent and W=9 with D=10 across contextual publish, cancel request, cancellation arbitration, watermark close, dispatch, completion and contextual replacement. Every operation must reject atomically with InvariantViolation.
- Candidate-local unwatermarked claim_next() remains deliberately non-comparable; its subsequent dispatch/completion now report the global lifecycle invariant failure rather than treating the state as a valid processed lifecycle.
- CI #46187809471 FAILED on HEAD 6aff7eef55ca7aa9b35eca83e58f841512c7759b. The run exposed that the generic validator result for processed lifecycle states was still being mapped as InvalidInput, and that globally rejecting candidate-local Claimed records broke existing exploratory P-D/W07 cases. This SHA is not validated.

P-D still has no Failed status or partial-effect ledger, so R2's Failed-state row is not claimed as covered. This work does not alter R2 and does not infer hardware timing.


### Correção do candidato de invariantes — 28/11/2026

- A fronteira foi refinada para não invalidar o claim local experimental: apenas Dispatched/Completed são invariantes globais no validador P-D; Claimed sem W continua candidate-local e não pode avançar para dispatch. Claimed com W retrograde permanece rejeitado pelo guard estrutural existente, mas sua correspondência com o caso R2 não é declarada direta enquanto o estado candidate-local não for distinguível.
- O código de validação pré-existente para Dispatched/Completed foi alterado para preservar explicitamente InvariantViolation, em vez de InvalidInput; a duplicação introduzida no primeiro patch foi removida.
- HEAD 6a0ed8d1fc3da272dd9d467f0d1affdff837620d validado por CI #46188000773 SUCCESS: R2 258/258 Linux e Windows; R3 316/316 Linux e Windows; corpus emitter 202/202 por OS; corpus canônico/replayável byte-identical; mutation checks R2 e Rust quality/unit regression PASS. Jobs de produção/hardware e Rust workspace SKIPPED.
- FUP-01 segue PARCIAL. R2/R1 permanecem intocados; nenhum código de produção CHRONOS/V2 foi criado.


### FUP-01 — Scheduled retrograde watermark crosswalk (28/11/2026; CI pendente)

- R2 test_scheduled_deadline_behind_closed_watermark_is_rejected_by_all_operations foi comparado com P-D. O protótipo já rejeitava globalmente eventos Scheduled em/atrás de W, mas faltava um teste diferencial que percorresse as operações equivalentes e verificasse atomicidade.
- Novo teste: test_p_d_w05_scheduled_event_behind_closed_watermark_is_rejected_by_all_operations. Estado preconstruído D=4/W=5; publish, cancel request, arbitration, close W, dispatch, completion e replacement devem retornar InvalidInput sem alterar o estado. **Disposição histórica:** naquele snapshot, `schedule_microstep` ainda não possuía operação P-D correspondente; essa lacuna foi fechada no §15 e a operação passou a ter cobertura funcional separada, fora do corpus W05 lifecycle de sete testes.
- HEAD 0138fe5d26e7947b2aa5833176fbce5b49156f4f validado por CI #46188350099 SUCCESS: R2 258/258 Linux e Windows; R3 317/317 Linux e Windows; corpus emitter 202/202 por OS; corpora canônico/replayável byte-identical; mutation checks R2 e Rust quality/unit regression PASS. O novo teste Scheduled D=4/W=5 passou Linux/Windows.


### Precisão de escopo — status Failed (28/11/2026)

A inspeção direta de R2 e P-A confirmou que ambos definem Failed como status terminal e incluem esse status no validador de watermark. As APIs W05 de deadline, porém, não expõem uma operação de transição para Failed. O ledger de efeitos parciais/recuperação pertence aos contratos separados de ResourceLedger, transações e snapshots; não deve ser atribuído ao modelo de deadline W05. P-D não possui o enum Failed, então a matriz de estado preconstruído Failed não é comparável neste candidato. Isso permanece uma lacuna de representação/validação, não uma autorização para adicionar um enum sem contrato de transição.


### FUP-01 — Claimed retrograde e fronteira candidate-local (28/11/2026)

- R2/P-A classificam Claimed com D além de W como InvariantViolation. P-D agora preserva esse código no guard de Claimed com W existente e insuficiente; o teste diferencial percorre todas as operações comparáveis com W=9/D=10.
- O caso W ausente não é tratado como equivalente: claim_next() cria um Claimed candidate-local sem W e os testes existentes exigem que continue possível selecionar candidatos sem transformar isso em claim global. Dispatch rejeita essa origem; completion antes de dispatch continua InvalidInput. Não se declara paridade para o caso R2 Claimed/W ausente.
- Teste atualizado: test_p_d_w05_claimed_and_processed_states_require_closed_watermark_on_every_operation.
- HEAD  e8eeb8fdb2fb9e26458d8d358da5d3ee8731081a; CI #46188553676 SUCCESS: R2 258/258 Linux e Windows; R3 317/317 Linux e Windows; corpus emitter 202/202 por OS; corpus canônico/replayável byte-identical; mutation checks R2 e Rust quality/unit regression PASS. Jobs de produção/hardware, Rust workspace e documentation patch hygiene SKIPPED.
- FUP-01 permanece PARCIAL pelo caso Claimed/W ausente, Failed sem representação P-D e demais não comparáveis documentados.


### FUP-01 — tipo inválido de agenda e validação estrutural sem dereference (28/11/2026)

- Novo teste `test_p_d_w05_non_agenda_state_is_rejected_without_dereference`: oito entradas públicas P-D (publish low-level/contextual, request_cancel, arbitrate, close_watermark, dispatch, complete, replace) recebem `None`, retornam `InvalidInput` e preservam o valor de estado (`None`) sem dereference/exception.
- HEAD `b80247e6bf1953b295b76565aa1aa9d3dc007fc2`; CI #46188764514 SUCCESS: R2 258/258 Linux e Windows; R3 318/318 Linux e Windows; corpus emitter 202/202 por OS; corpora canônico/replayável byte-identical; mutation checks R2 e Rust quality/unit regression PASS. Jobs de produção/hardware, Rust workspace e documentation patch hygiene SKIPPED.
- A cobertura estrutural P-D inclui ainda container de participantes esperado, entradas de eventos e cancelamentos pendentes malformadas; wrappers/clock-domain/profile específicos do modelo R2 permanecem não comparáveis quando não há tipo equivalente em P-D.
- FUP-01 permanece PARCIAL; PR sem merge.

### FUP-01 — fechamento de W atrás de claim candidate-local (28/11/2026)

- Finding P2 da revisão da PR #1290: `claim_next()` podia marcar um evento em D=10 como `Claimed` sem W; em seguida, `close_watermark(5)` aceitava e publicava W=5, deixando `Claimed` além da fronteira fechada. A próxima operação detectava `InvariantViolation`, tarde demais.
- Correção P-D: `close_watermark()` agora verifica, antes de qualquer mutação, se existe evento já `Claimed` com D maior que o W solicitado. Nesse caso retorna `InvariantViolation` e preserva a instância/estado de entrada.
- Teste: `test_watermark_close_rejects_target_behind_candidate_local_claim_atomically` — claim candidate-local em D=10, tentativa W=5, rejeição e atomicidade.
- Esta correção **não** transforma `claim_next()` em claim lógico R2/P-A. O cenário sem W continua candidate-local e não comparável; não foi adicionada alegação de paridade diferencial.
- Código: HEAD `cd2d0e69ee8f01bc74003d7e1989f1eb9b6bd323`. CI #46194227810 está **IN PROGRESS** no momento deste registro; resultados Linux, Windows, corpus e mutation checks ainda não devem ser marcados PASS.
- FUP-01 permanece PARTIAL; nenhum gate é promovido.


### FUP-01 — closed-watermark/equal-deadline microstep differential (28/11/2026)

- Added in PR #1290: `test_p_d_w05_closed_watermark_rejects_equal_deadline_even_with_microstep`. The fixture closes W at 10, publishes D=10 with an explicit microstep, and requires `LateInput`, no mutation and normalized state parity with P-A.
- This replaces the prior P-D crosswalk to the open-watermark same-instant microstep test for R2-T15 `test_closed_watermark_rejects_equal_deadline_even_with_microstep`; the R2 reference package was not changed.
- Validated PR #1290 HEAD `f08302fefd2a27aca8759cba0b72a1d74684ed15`, CI #46204453045 [SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46204453045): R2/R3 Linux and Windows jobs passed; canonical and replayable corpora were byte-identical across platforms; R2 mutation checks passed. Local suites: R3 324/324, R2 256/256, R2 atomicity 10/10.
- Jobs outside the Python/R2/R3 scope were SKIPPED where reported; they are not counted as PASS. Rust quality/clippy was not run locally because Cargo is unavailable.
- At this validation snapshot, **FUP-01 remained PARTIAL**; the identified gaps included publication validation precedence against retrograde time, preconstructed active-generation invariants and non-comparable lifecycle/structural cases. No R4/R5 approval or production-code authorization was implied.

## 9. Previous W05 validation — PR #1290 (28/11/2026)

- Validated PR #1290 HEAD at that point: `b38f329854419c111c27dd8baeb069236d8b9df9`; CI #46205127658 and #46205458818 SUCCESS.
- Both CI runs report R3 Linux/Windows, independent R2 Linux, R2 Python Windows and byte-equivalence of canonical/replayable corpora as PASS. Production/hardware jobs are SKIPPED, not PASS.
- Local R3 suite at `b38f329`: 328/328 PASS; the two directed preconstructed-generation tests passed; `git diff --check` PASS. The P-A/R2 owner-invalid test and P-D/P-A counterpart are included in that suite.
- R2 reference files remain unchanged. No production Rust code was changed; local `cargo fmt`/`clippy` were NOT RUN because Cargo is unavailable.
- **FUP-01 remains PARTIAL.** The new chain and four active statuses cover only the named fixtures/operations. Other all-operations lifecycle, malformed-book, `Failed`-status and candidate-local `Claimed`/absent-W gaps remain. W06 is UNKNOWN and W07 UNKNOWN/BLOCKED; no R4/R5 gate is promoted, and no production CHRONOS/V2 code is authorized.

## 10. Previous W05 validation — existing-watermark close boundary (28/11/2026)

- Latest validated PR #1290 HEAD: `14099bd8c83cad2d96133f694d9bece828d43f1e`. CI #46206302100 [SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46206302100).
- Added R2-T06 crosswalk for `close_watermark_rejects_deadline_equal_to_existing_watermark` and `close_watermark_rejects_scheduled_deadline_behind_existing_watermark`: P-A→R2 and P-D→P-A compare D=W=5 and D=4<W=5 while attempting W=6. Both paths require `InvalidInput`, unchanged state and no claimed events.
- CI reports R3 Linux/Windows, independent R2 Linux, R2 Python Windows and canonical/replayable corpus byte-equivalence as PASS. Production/hardware-specific jobs are SKIPPED, not PASS.
- Local R3 suite: 330/330 PASS; both new directed tests passed; `git diff --check` PASS. No R2 reference file or production Rust source changed.
- The pre-existing broad R3 CI job also runs bundled W08/W09 matrix steps; their outputs are not claimed as FUP-05 or equivalence evidence. Those gates remain subject to their backlog criteria.
- At that validation snapshot, **FUP-01 remained PARTIAL**: the new cases covered only `close_watermark` for the named fixtures; all-operations equality parity, orphan/owner-mismatched book validation and other lifecycle/structural gaps remained. W06 was UNKNOWN and W07 UNKNOWN/BLOCKED; no R4/R5 gate was promoted and no production CHRONOS/V2 code was authorized.

## 11. Latest W05 validation — cancellation arbitration integrity (28/11/2026)

- Validated PR #1290 HEAD: `4526b6d0cd87d4f17e73721f488b4be6aab32308`; CI #46206862987 [SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46206862987).
- R2-T06 `test_arbitration_rejects_orphan_and_owner_mismatched_cancellations` is now crosswalked: P-A→R2 and P-D→P-A cover owner mismatch, orphan cancellation and `CancelPending` without a matching cancellation request. Each must return `InvalidInput`, preserve the full input state and claim no event.
- P-D's disposable validator now enforces the inverse relation between `CancelPending` events and pending cancellation requests. P-A and `verification/r2_reference/` remain unchanged; no production Rust code was changed.
- CI: 7 checks PASS and 16 SKIPPED, with 0 failures and 0 pending. R3 Linux/Windows, R2 independent Linux, R2 Python Windows, canonical/replayable corpus byte-equivalence, Rust quality and impact classification PASS. Hardware/product jobs are SKIPPED, not PASS.
- Local validation: P-A 56/56, P-D/P-A differential 37/37, full R3 suite 331/331, and `git diff --check` PASS.
- Bundled W08/W09 steps in the pre-existing R3 job are not used as FUP-05 or equivalence evidence; their backlog criteria remain unchanged.
- **FUP-01 remains PARTIAL.** This closes only the named cancellation-integrity crosswalk; other applicable R2-T06/T15, lifecycle and structural cases remain. W06 remains UNKNOWN; W07 remains UNKNOWN/BLOCKED. No R4/R5 gate is promoted and no production CHRONOS/V2 code is authorized.


## 12. W05 all-operations watermark crosswalk — CI validated (28/11/2026)

This addendum refines the R2-T06 watermark/lifecycle rows above. It compares the common observable contract and deliberately excludes candidate-local or unrepresented states.

### R2-T06 cases

| R2 reference case | P-A ↔ R2 crosswalk | P-D ↔ P-A crosswalk | Classification and boundary |
|---|---|---|---|
| `test_scheduled_deadline_behind_closed_watermark_is_rejected_by_all_operations` | `test_scheduled_watermark_invariant_matches_r2_for_all_comparable_operations` and `test_close_watermark_rejects_scheduled_deadline_at_or_behind_existing_watermark_matches_r2`; preconstructed `Scheduled` event at D=W=5 and D=4<W=5, with an attempted close to W=6. | `test_p_d_w05_closed_watermark_invariant_matches_p_a_for_all_comparable_operations`; same two deadline boundaries and seven shared operations: contextual publish, cancel request, arbitration, close W, dispatch, completion and contextual replacement. | **Direct for the seven shared operations and these fixtures:** both edges require `InvalidInput`, unchanged state and no claimed effects; P-A/P-D canonical state projections match. R2/P-A/P-D `schedule_microstep` has separate functional differential coverage documented in §15; it is deliberately excluded from the seven-test W05 lifecycle corpus and is not one of the seven shared lifecycle operations. |
| `test_claimed_and_processed_deadlines_require_closed_watermark` | `test_processed_watermark_invariant_matches_r2_for_dispatch_and_completion`; preconstructed `Claimed`, `Dispatched`, `Completed` and `Failed` at D=10 with W absent and W=9; dispatch and completion compare directly with R2. | `test_p_d_w05_processed_watermark_invariant_matches_p_a_on_all_operations`; seven shared operations for `Claimed` at W=9 and `Dispatched`/`Completed` at W absent or W=9, D=10. | **Direct only for represented state/condition pairs:** P-A/R2 require `InvariantViolation` and no mutation; P-D/P-A require the same for `Claimed` with W=9 and `Dispatched`/`Completed` with W absent or W=9. P-D has no `Failed` status. `Claimed` with W absent is excluded from parity because `claim_next()` is candidate-local; it is not the R2 logical claim. |
| Generation replacement with a successor at the closed watermark (replacement atomicity subset) | `test_replacement_rolls_back_when_successor_is_at_closed_watermark_matches_r2`; existing generation at D=10/W=5, replacement generation at D=5. | `test_p_d_w05_replacement_rolls_back_if_successor_is_at_closed_watermark`; identical W/D fixture and contextual replacement. | **Direct for this fixture:** both return `LateInput`, preserve the entire input state and claim no event. This does not establish all replacement descriptor-precedence or generation-fencing cases. |

### R2-T15 cases applicable to W05

| R2-T15 reference case | W05 correspondence | Assessment / limit |
|---|---|---|
| `test_closed_watermark_rejects_equal_deadline_even_with_microstep` | Existing P-A/R2 `test_publication_at_closed_watermark_is_late` and P-D/P-A `test_p_d_w05_closed_watermark_rejects_equal_deadline_even_with_microstep`. | **Direct for the exact explicit-microstep publication fixture.** The new all-operations D=W/D<W cases above use preconstructed `Scheduled` state and do not claim explicit-microstep parity for every operation. |
| `test_invalid_deadline_descriptor_precedes_retrograde_time_classification` | Existing P-A/R2 `test_invalid_owner_precedes_retrograde_time_classification_matches_r2` and P-D/P-A `test_p_d_w05_invalid_owner_precedes_retrograde_time_classification_matches_p_a`. | **Direct for blank owner versus retrograde time only;** not all malformed descriptor classes. |
| `test_missing_participant_blocks_before_partial_late_frontier` | Existing P-A missing-participant cancellation case and P-D/P-A incomplete-participant/watermark mismatch case. | **Partial:** related result classes are covered, but full state/frontier parity is not established as a byte-for-byte R2 differential. |
| `test_owner_progress_equal_deadline_without_microstep_is_indeterminate_on_open_cut` | Existing P-A `test_publication_at_owner_progress_requires_microstep`. | **Direct for result class only;** retain the fixture-shape limitation recorded in row 45. |
| T15 invalid replay conversion, irreversible commit, snapshot/IRQ acknowledge, incompatible restore and same-frontier retry cases | No new W05 crosswalk. | **Out of scope** for W05 as classified in rows 42 and 46–49; retain under replay, W08 or W09/T11. |

### Candidate validation status

- Implementation branch: `research/chronos-r3-fup01-w05-watermark-all-ops`, candidate SHA `ba4797bd098ee448e9dbc37acdee127256ad5417`; CI [#46213397812 SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46213397812). Independent R2 Linux, R2 Python Windows, R3 Linux and R3 Windows jobs passed; the W05 corpus equivalence gate also passed.
- W05 CI artifacts: Linux `r3-w05-crosswalk-linux.json` and Windows `r3-w05-crosswalk-windows.json` each contain 55,519 bytes and have identical SHA-256 `6bacc7e58ab01c2ffb57c1bca9dfb6bb7a54d5933f40c486605ab94fc4d7fbbf`; downloaded artifacts were also compared with `cmp` (**PASS**). Both identify `git_head=ba4797bd098ee448e9dbc37acdee127256ad5417`, 7 emitter tests, 116 cuts (33 differential P-A/R2 and 83 deterministic-property), 87 fixtures, and trace digest `6ab6e5118e8aeaf74186d361b1bd4b75bc8c156cf014c5e9fc494acdbc66c3fb`.
- Local Linux: R3 suite 337/337 PASS. Two local W05 emissions were byte-identical; this is same-OS repeatability and is separate from the now-passing Linux/Windows CI equivalence above.
- Clean-worktree R2 reference runner: 256/256 PASS; R2 source remains unchanged. The P-A canonical/replayable emitter also passed locally (211 selected tests); existing W06/W07 replay divergences remain declared and unresolved.
- Hardware/production-specific and unrelated conditional jobs reported by this workflow were SKIPPED, not PASS; they are outside this disposable Python crosswalk's evidence. No production code was changed.
- FUP-01 remains **PARTIAL**. `Failed` is not represented in P-D, unwatermarked candidate-local `Claimed` is not comparable, R2 `schedule_microstep` lacks a P-D equivalent, and remaining malformed-state/descriptor cases are not closed by this crosswalk. W06 remains UNKNOWN; W07 remains UNKNOWN/BLOCKED. No R4/R5 gate or production CHRONOS/V2 implementation is implied.


## 13. FUP-01 targeted dispositions — R1 v0.3.22 / validated HEAD 1d647326 (09/12/2026)

**Disposition:** the four targeted gaps below are now explicitly classified. This addendum does **not** close the entire FUP-01 matrix: other R2-T06/T15 rows still assessed Partial remain open until their exact scope is covered or justified. Overall FUP-01 therefore remains **PARTIAL**. No R3 gate approval is implied.

**Evidence baseline:** branch `research/r3-r1-v0322-c16-20261209c`, HEAD `1d647326faf487ee778484fdaa5b9a502fc61b6e`; GitHub Actions [#48225343237](https://github.com/leonardo201800478/SUN/actions/runs/48225343237) SUCCESS. R3 suite 494/494 Linux and Windows; independent R2 419/419 on both platforms; R2-B candidate 411/411 on both; applicable mutation checks PASS. These test results apply to this code SHA, not to later documentation commits.

### 13.1 R2/P-A `Failed` deadline status vs P-D

- **R1 contract:** §5 defines deadline ownership, identity/generation, cancellation/replacement and causal dispatch. R1 §7.2 defines `Falha` for bus transactions, including partial-effect preservation and explicit recovery; it does not define a W05 deadline-failure transition.
- **R2 observation:** `DeadlineStatus.FAILED` exists and is included in the preconstructed claimed/processed watermark invariant. R2 test `test_claimed_and_processed_deadlines_require_closed_watermark` exercises it as a validator state. The W05 deadline API does not expose a transition that moves a deadline to Failed.
- **P-A observation:** the deadline model also carries a terminal Failed status for the preconstructed validation boundary; this does not add a W05 failure/recovery operation.
- **P-D observation:** `EventStatus` has Scheduled, CancelPending, Cancelled, Superseded, Claimed, Dispatched and Completed; it has no Failed status or partial-effect ledger.
- **Classification:** **NOT COMPARABLE — W05 representation/operation boundary.** The R2 preconstructed Failed-state invariant is real, but no equivalent P-D state exists and R1 does not require inventing a deadline failure transition. Transaction failure/partial effects remain owned by the R1 §7 transaction contract and the separate W08/transaction evidence.
- **Disposition:** do not add a bare Failed enum to P-D and do not equate it with Cancelled, Superseded or Completed. No new W05 transition test is justified without a contract-defined deadline-failure operation. Preserve this as an explicit candidate representation limit.

### 13.2 `Claimed` without a closed watermark

- **R1 contract:** §3.2 distinguishes progress from semantic completion; §5 requires causal dispatch; §16.1 admission and watermark rules prevent processing beyond a closed causal frontier. A logical claim/dispatch must not bypass the closed cut.
- **R2 observation:** `_validate_book_state()` treats Claimed, Dispatched, Completed and Failed as processed states requiring a present watermark covering the deadline. The R2 test `test_claimed_and_processed_deadlines_require_closed_watermark` covers W absent and W behind D.
- **P-A observation:** the comparable logical claim is made atomically by closing W; it does not treat the exploratory local selection as a global claim.
- **P-D observation:** `claim_next()` deliberately permits a candidate-local selection without W. `dispatch_event()` rejects that state with InvariantViolation; `complete()` rejects completion before a valid dispatch. Tests: `test_p_d_w05_unwatermarked_claim_cannot_dispatch_or_complete` and `test_p_d_w05_claimed_and_processed_states_require_closed_watermark_on_every_operation` (the W-absent Claimed case is explicitly excluded from parity).
- **Classification:** **CANDIDATE-LOCAL / NOT COMPARABLE** for `claim_next()` without W. It is a selection primitive, not the R2/P-A logical claim operation.
- **Disposition:** preserve the distinction. Do not count the local claim as R2 equivalence. Existing tests are discriminating evidence; no change to R2 or P-D is justified.

### 13.3 R2 `schedule_microstep` and P-D — historical disposition

**Superseded by §15:** the following describes the earlier gap before the explicit P-D operation was added. Current P-A/R2 and P-D/P-A evidence is documented in §15.

- **R1 contract:** §5 rule 7 requires explicit same-instant microstep/delta-cycle progress with a finite safety limit. It does not prescribe a concrete API.
- **R2 observation:** `schedule_microstep()` admits a same-instant child at `current_microstep + 1`, validates the descriptor and finite limit, and preserves the book on rejection. R2 tests include `test_same_instant_child_increments_microstep`, `test_same_instant_child_preserves_an_earlier_closed_watermark`, `test_same_instant_child_at_closed_watermark_is_late_without_mutation`, `test_microstep_limit_is_explicit_and_does_not_mutate` and `test_invalid_microstep_descriptors_are_invalid_input_without_exception`.
- **P-A observation:** `p_a_microsteps.py` models same-instant obligation cycles and child admission; W07 keeps its explicit UNKNOWN/causal counterexamples.
- **P-D observation:** `publish_with_context()` accepts an explicit microstep field and enforces the configured limit/frontier. The paired test `test_p_d_w05_same_instant_microstep_order_and_budget_match_p_a` validates that overlap. P-D does not expose the R2 operation's `current_microstep` child-admission transition or its full parent/child progression semantics; an event field is not an operation-level equivalent.
- **Classification:** **PARTIAL OVERLAP; NOT COMPARABLE for the complete `schedule_microstep` operation.** Explicit microstep publication and budget are covered; child scheduling semantics are not demonstrated by that test.
- **Disposition:** retain the P-D API as implemented and record the missing operation-level mapping. Do not relabel ordinary publication as `schedule_microstep` or claim full equivalence. Reopen only if P-D is explicitly intended to implement the same child-admission operation under the R1 contract.

### 13.4 Malformed states and descriptors

- **R1 contract:** §§3, 5, 7 and 16 require explicit error classes, no silent mutation on invalid input, bounded resources and preservation of transaction/deadline identity. R1 does not require every prototype to expose identical Python wrapper types.
- **R2 observation:** `test_deadlines.py` includes malformed expected-participant containers, non-ClockDomain values, non-DeadlineBook inputs, malformed deadline/pending-cancellation entries, invalid dispatch/completion descriptors, malformed watermark books, invalid microstep descriptors and unhashable domain identities.
- **P-A/P-D executable evidence:** the current P-D/P-A differential suite includes `test_p_d_w05_malformed_expected_participant_container_is_rejected_atomically`, `test_p_d_w05_malformed_deadline_entries_are_rejected_atomically`, `test_p_d_w05_malformed_pending_cancellation_entries_are_rejected_atomically`, `test_p_d_w05_dispatch_and_completion_reject_invalid_descriptors_atomically`, `test_p_d_w05_invalid_cancellation_descriptors_match_p_a_without_mutation` and `test_p_d_w05_non_agenda_state_is_rejected_without_dereference`. P-D standalone also tests `test_malformed_heap_entry_is_rejected_without_exception`. These tests assert rejection and preservation of the candidate input state for their stated shapes.
- **Comparable subset:** malformed participant-container, event/deadline-entry and pending-cancellation shapes represented by both P-A and P-D have P-D/P-A differential evidence. Invalid dispatch/completion and cancellation descriptors have explicit P-D/P-A negative tests.
- **NOT COMPARABLE subset:** R2-only runtime type wrappers (for example non-ClockDomain/non-DeadlineBook objects and unhashable clock-domain identity) have no corresponding P-D type or API surface. P-D's `None` agenda and malformed heap tests are candidate-specific structural guards, not proof of R2 type-equivalence.
- **Classification:** **PARTIAL**, with the comparable shapes covered and R2-only wrapper cases explicitly not comparable. Do not claim blanket malformed-state parity.
- **Disposition:** retain the existing discriminating tests. Any additional test must target a missing shared input shape or operation and assert error class plus atomic no-mutation; do not duplicate type cases that cannot exist in P-D.

### 13.5 Preserved boundaries and overall status

- W06 physical phase remains **UNKNOWN**; synthetic phase bases remain distinct and are not promoted to physical evidence.
- W07 physical B/C relation remains **UNKNOWN/BLOCKED**; `W07_PENDING_COMMUTATIVE_SIBLING_OVERTAKE` remains preserved, with no insertion-order precedence.
- W09 remains **CANDIDATE-LOCAL** where per-device acknowledge ledgers or deadline owner/effect identity are absent; no ledger or identity is fabricated.
- At the time of this original addendum, remaining rows in §§2–3 were not fully reconciled. Sections 14–17 provide the current inventory and evidence update; residual non-comparable/candidate-local cases remain explicit. **FUP-01 remains PARTIAL; R3 remains HOLD.**
- No R1/R2 source, production Rust/CHRONOS code, or hardware model was changed.


## 14. Current R2-T06 inventory reconciliation — R1 v0.3.22 (09/12/2026)

**Current source inventory:** `SUN-V2/verification/r2_reference/test_deadlines.py` contains **93 unique test methods**. The historical §2 matrix contains 80 identifiers. Five identifiers in that historical table are no longer present in the current source; eighteen current methods were not represented in that table. The old rows are retained as history rather than silently rewritten.

**Retired identifiers in the historical §2 snapshot:**

- `publication_rejects_successor_while_prior_generation_is_scheduled`
- `successor_publication_rejects_prior_cancel_pending_generation`
- `cancel_frontier_requires_owner_in_declared_and_present_participants`
- `cancel_at_deadline_uses_explicit_microstep_or_phase_order`
- `distinct_microsteps_order_noncommutative_same_instant_events`

**Eighteen current R2 methods absent from the historical matrix and their current evidence:**

| Current R2 method | P-A direct R2 evidence | P-D differential evidence / disposition |
|---|---|---|
| `publication_retroactivity_precedes_unbound_phase_relation` | `test_publication_retroactivity_precedes_unbound_phase_relation_matches_r2` | `test_p_d_w05_retroactivity_precedes_unbound_phase_relation_like_p_a` |
| `publication_empty_or_owner_omitted_class_set_is_blocked` | `test_publish_input_class_empty_missing_or_owner_omitted_is_blocked_matches_r2` | `test_p_d_w05_per_input_class_publish_and_cancel_block_like_p_a` |
| `cancellation_empty_or_owner_omitted_class_set_is_blocked` | `test_cancel_input_class_empty_or_owner_omitted_is_blocked_matches_r2` | `test_p_d_w05_per_input_class_publish_and_cancel_block_like_p_a` |
| `replacement_uses_its_own_participant_class` | `test_replacement_uses_its_own_input_participant_class_matches_r2` | `test_p_d_w05_replacement_uses_its_own_participant_class_like_p_a` |
| `generation_error_precedes_participant_and_temporal_errors` | `test_generation_error_precedes_incomplete_participant_and_temporal_errors_matches_r2` | `test_p_d_w05_unbound_generation_error_precedes_participant_and_time_like_p_a` |
| `generation_error_precedes_invalid_participant_conversion` | `test_generation_error_precedes_invalid_participant_conversion_matches_r2` | **NOT COMPARABLE in P-D:** `AgendaParticipant` is already represented in common-time coordinates and has no local-to-common conversion ratio. P-A compares directly with R2. |
| `owner_microstep_is_rejected_when_non_owner_has_reached_deadline` | `test_owner_microstep_is_rejected_when_non_owner_has_reached_deadline_matches_r2` | `test_p_d_w05_owner_microstep_rejects_non_owner_at_deadline_like_p_a` |
| `owner_microstep_is_allowed_only_when_non_owner_is_strictly_behind` | `test_owner_microstep_is_allowed_only_when_non_owner_is_strictly_behind_matches_r2` | `test_p_d_w05_owner_microstep_allowed_only_when_non_owner_is_strictly_behind_like_p_a` |
| `cancel_frontier_blocks_when_owner_is_omitted_from_class_set` | `test_cancel_input_class_empty_or_owner_omitted_is_blocked_matches_r2` | `test_p_d_w05_per_input_class_publish_and_cancel_block_like_p_a` |
| `publication_and_cancellation_block_without_complete_owner_sets` | `test_publication_and_cancellation_block_without_complete_machine_participants_matches_r2` | `test_p_d_w05_incomplete_machine_participants_block_publish_and_cancel_like_p_a` |
| `cancel_retroactivity_precedes_unbound_phase_relation` | `test_cancel_retroactivity_precedes_unbound_phase_relation_matches_r2` | `test_p_d_w05_retroactivity_precedes_unbound_phase_relation_like_p_a` |
| `cancel_at_deadline_requires_profile_owned_phase_relation` | `test_cancel_at_deadline_microstep_numbers_are_not_profile_owned_order_matches_r2` | `test_p_d_w05_c_equals_d_numeric_microsteps_remain_unknown_like_p_a`; synthetic phase-basis comparisons remain candidate-local, not physical evidence. |
| `distinct_microsteps_do_not_order_noncommutative_same_instant_events` | `test_cross_microstep_noncommutative_events_do_not_gain_order_from_level` (now direct R2 comparison) | `test_p_d_w05_cross_microstep_noncommutative_tie_remains_unknown_like_p_a` |
| `replacement_blocks_when_its_own_participant_set_is_absent_or_incomplete` | `test_replacement_blocks_when_its_own_input_class_is_missing_empty_or_incomplete_matches_r2` | `test_p_d_w05_replacement_blocks_when_its_own_input_class_is_missing_empty_or_incomplete_like_p_a` |
| `malformed_replacement_participant_declaration_is_invalid` | `test_malformed_replacement_input_participant_declaration_is_invalid` | `test_p_d_w05_malformed_replacement_input_class_is_invalid_like_p_a` |
| `publication_rejects_duplicate_effect_identity_without_mutation` | `test_duplicate_effect_identity_is_rejected_at_publication_matches_r2` | `test_p_d_w05_duplicate_effect_identity_is_rejected_like_p_a` |
| `replacement_rejects_duplicate_successor_effect_identity_without_mutation` | `test_duplicate_successor_effect_identity_is_rejected_atomically_matches_r2` (direct R2 comparison) | `test_p_d_w05_replacement_rejects_duplicate_successor_effect_identity_like_p_a` |
| `preconstructed_duplicate_effect_id_book_is_rejected_without_mutation` | `test_preconstructed_duplicate_effect_identity_is_rejected_without_mutation_matches_r2` | `test_p_d_w05_preconstructed_duplicate_effect_identity_is_rejected_like_p_a` |

The eighteen current R2 cases above now have direct P-A/R2 evidence. P-D has a corresponding differential fixture for every row except the explicitly NOT COMPARABLE local-to-common conversion case; synthetic profile-owned phase relations remain candidate-local. The R2 oracle and its test sources were not modified.

## 15. R2 `schedule_microstep` now has an explicit P-D operation

The former P-D gap is closed at the prototype API level; it is no longer mapped merely by the presence of an event `microstep` field.

- **R2 operation:** `deadline_reference.schedule_microstep()` validates the book and descriptor, checks the finite microstep limit, rejects a child when a higher same-instant microstep already exists, and publishes the child at `current_microstep + 1`. The closed-watermark rule and no-mutation error behavior remain active.
- **P-A operation:** `p_a_deadline_lifecycle.schedule_microstep()` exposes the same operation-level wrapper and is directly compared with R2.
- **P-D operation:** `p_d_discrete_agenda.schedule_microstep()` exposes a distinct operation, builds the corresponding one-owner same-instant context, applies the same increment/limit/order checks, and publishes through the contextual agenda path.
- **Differential coverage:** P-A/R2 tests cover child increment, an earlier closed watermark, equality with closed W, the finite limit, an out-of-order child and malformed descriptors. P-D/P-A tests cover the same boundaries. The P-D operation is now **DIRECTLY COMPARABLE for these tested API/descriptor semantics**.
- **Commutativity:** P-D `AgendaEvent` now preserves the explicit commutative declaration through claim, cancellation, dispatch and completion transitions. Two same-instant events may use that declaration only when both explicitly mark themselves commutative and no explicit pair constraint says UNKNOWN. An explicit UNKNOWN pair constraint is never overridden. Numeric microstep values alone still do not establish causal or physical precedence.
- **Limit:** this is a disposable Python prototype comparison. It does not prove a physical SMS delta-cycle ordering or authorize production CHRONOS code. The P-D/P-E paired benchmark matrix explicitly excludes `schedule_microstep`; no performance claim is made for this new operation.
- **W05 corpus metadata (AUD-W05-01):** `schedule_microstep` is separate functional coverage, not one of the seven shared W05 lifecycle operations. The W05 emitter records its R2→P-A and P-A→P-D test mapping under `scope.separate_functional_coverage` and deliberately excludes it from the seven-test lifecycle corpus. The operation is also excluded from C16 performance measurement.

**Comparison graph clarification (post-audit 11/12/2026):** the direct edges are R2→P-A through `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2`, and P-A→P-D through `test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically`. P-D→R2 is only a transitive inference over the shared tested cases; it is not a third independent differential. This graph does not establish global equivalence outside those fixtures/descriptors. The overall FUP-01 disposition remains **PARTIAL**.

## 16. Per-input-class participants, generation precedence and effect identity

The P-A `ADeadlineContext` and P-D `AgendaContext` now model separate participant declarations for `deadline_publish`, `deadline_cancel` and `deadline_replace`.

- Missing, empty, incomplete or owner-omitting input-class sets block the relevant operation without mutation.
- Malformed declarations and participant names outside the machine's declared participant set are invalid input.
- Replacement uses its own `deadline_replace` participant class; it does not silently reuse publication or cancellation participants.
- Publication validates generation monotonicity before participant/temporal admission errors where the R2 contract establishes that precedence.
- Owner microstep publication is allowed at the owner's progress only when every non-owner participant in that input class is strictly behind the deadline. A non-owner at or beyond D blocks publication.
- Duplicate effect identities are rejected both in preconstructed books and on new publication/replacement, without mutating the prior state.
- At C=D, a numeric microstep difference alone remains UNKNOWN. A profile-owned phase relation may be represented synthetically for prototype comparison, but no physical phase fact is inferred.

The current R3 suite validates these behaviors at Linux/Windows on the exact CI SHA recorded in §17. These additions change only disposable Python prototypes and tests; R1, R2 and production Rust/CHRONOS remain unchanged.

## 17. Residual classifications and current validation

**Residuals intentionally preserved:**

- **Failed:** R2/P-A carry a terminal `Failed` deadline status in preconstructed-state validation. R1 does not define a W05 deadline-failure transition; partial-effect/failure recovery belongs to the separate transaction/ResourceLedger contract. P-D has no `Failed` status or partial-effect ledger. Classification: **NOT COMPARABLE**, not a missing enum to fabricate.
- **Claimed without W:** P-D `claim_next()` remains a candidate-local selection primitive. It cannot dispatch or complete without a valid closed watermark and is not the R2/P-A logical claim. Classification: **CANDIDATE-LOCAL / NOT COMPARABLE**.
- **Malformed R2-only wrappers:** non-`ClockDomain`/non-`DeadlineBook` wrappers and unhashable clock-domain identity have no P-D type/API counterpart. Shared malformed participant containers, deadline entries, pending cancellations and dispatch/completion descriptors are covered by atomic negative tests. Classification: shared subset covered; R2-only wrappers **NOT COMPARABLE**.
- **Invalid local-to-common conversion precedence:** P-A compares directly with R2; P-D's common-time-only participant representation has no equivalent conversion input. Classification: **NOT COMPARABLE in P-D**.
- **W06:** physical phase remains **UNKNOWN**; synthetic phase bases remain distinct.
- **W07:** physical B/C relation remains **UNKNOWN/BLOCKED**; `W07_PENDING_COMMUTATIVE_SIBLING_OVERTAKE` remains preserved without insertion-order precedence.
- **W09:** acknowledge ledgers and deadline owner/effect identities remain **CANDIDATE-LOCAL** where the candidate lacks per-device or owner/effect state. No ledger or identity is fabricated.

R2 `test_atomicity.py` currently contains **11 methods**. W05-applicable cases remain limited to the descriptor/retroactivity, missing-participant, closed-watermark/equal-deadline and owner-progress boundaries already classified in §3. Replay conversion, irreversible transaction commit and snapshot/acknowledge/restore cases remain under their owning replay, W08 or W09 contracts; they are not absorbed into W05.

**Current validation:** PR #1634, branch `research/r3-r1-v0322-c16-20261209c`, code/test HEAD `9b03993a1e70671fc0caba684dd974fc6ef95b38`; CI [#48303873664](https://github.com/leonardo201800478/SUN/actions/runs/48303873664) SUCCESS. R3 537/537 Linux and Windows; independent R2 419/419 Linux and Windows; R2-B candidate 411/411 Linux and Windows; mutation checks PASS; P-A trace/replayable/W05 corpora byte-identical across Linux/Windows. The detailed C16 evidence is in the updated `R3_C16_RESOURCE_AUDIT.md`.

**Gate disposition:** the four original FUP-01 gaps and the newly inventoried R2-T06 cases now have explicit executable mappings or technically justified non-comparable/candidate-local dispositions. The overall FUP-01 remains **PARTIAL** because the residuals above are intentionally not promoted to equivalence and the W06/W07/W09 physical/candidate-local boundaries remain unresolved. **R3 remains HOLD / NOT APPROVED; R4 NOT STARTED; R5 NOT APPROVED.** No merge or production CHRONOS/V2 implementation is authorized.


## 18. Auditoria semântica T15 e revalidação no HEAD 4b1dc24 (09/12/2026)

**HEAD documental e de execução CI:** `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`.
**Último SHA com alterações executáveis:** `9b03993a1e70671fc0caba684dd974fc6ef95b38`; o commit 4b1dc24 contém somente Markdown e a CI foi novamente executada no HEAD 4b1dc24.
**CI exata:** [#48304610521](https://github.com/leonardo201800478/SUN/actions/runs/48304610521) — SUCCESS.

### Reclassificação de dois casos T15

A inspeção dos corpos de teste em `verification/r2_reference/test_atomicity.py` demonstra que duas linhas historicamente classificadas como PARTIAL na tabela §3 não são operações W05:

1. `test_missing_participant_blocks_before_partial_late_frontier` constrói `ReplayState`, `InputContract` e `ExternalInput`, chama `accept_input()` e verifica bloqueio sem mutação. É admissão de entrada de replay, não publicação, cancelamento ou arbitragem de deadline. O teste P-A `test_cancel_blocks_when_declared_participant_is_missing` executa `cancel_deadline()`; o mesmo resultado `BLOCKED` não demonstra equivalência semântica entre operações diferentes. **Classificação corrigida para OUT OF SCOPE em FUP-01/W05.**
2. `test_retrograde_advance_and_internal_regression_have_distinct_results` chama `advance()` e verifica `LateInput` versus `InvariantViolation`. O teste P-D de regressão de safe horizon cobre uma taxonomia relacionada, mas não uma operação W05 de deadline. **Classificação corrigida para OUT OF SCOPE em FUP-01/W05.**

Com isso, o subconjunto T15 diretamente aplicável a W05 contém três casos DIRECT: precedência de descriptor inválido sobre retroatividade, igualdade deadline/watermark fechado mesmo com microstep e owner-progress equality sem microstep. Os outros oito métodos T15 permanecem fora do W05, sob replay, avanço geral, transações ou W09 conforme suas operações reais.

Nenhum teste adicional é justificado por essas duas linhas: os contratos exercitados pertencem a outras superfícies e não devem ser simulados por um teste de cancelamento de deadline.

### Inventário e resíduos atuais

- R2 `test_deadlines.py`: 93 métodos atuais; cinco identificadores históricos retirados; dezoito métodos atuais reconciliados. Os 18 têm comparação direta P-A/R2; P-D tem comparação com P-A para 17 e um caso NOT COMPARABLE por não possuir conversão local-para-comum.
- P-D `schedule_microstep()`: DIRECT para os comportamentos funcionais explicitamente testados; o benchmark pareado C16 não mede essa operação.
- `Failed`: NOT COMPARABLE; não há transição W05 definida por R1.
- `Claimed` sem watermark: CANDIDATE-LOCAL / NOT COMPARABLE.
- Wrappers R2 sem tipo/API correspondente em P-D: NOT COMPARABLE.
- Conversão local-para-comum em P-D: NOT COMPARABLE.
- W06: UNKNOWN — fase física não demonstrada.
- W07: UNKNOWN/BLOCKED — relação física B/C não demonstrada; pending sibling overtake permanece.
- W09: CANDIDATE-LOCAL — não fabricar ledger de acknowledge por dispositivo nem identidade owner/effect ausente.

### Revalidação e artefatos exatos

- R3: 537/537 PASS Linux e Windows.
- R2 independente: 419/419 PASS Linux e Windows; mutation checks PASS; worktree CLEAN.
- R2-B derivado: 411/411 PASS Linux e Windows; mutation checks PASS.
- 10 verificações PASS e 3 SKIPPED por aplicabilidade; SKIPPED não é PASS.
- P-A trace: 199 fixtures / 1.660 cuts; digest `bdc83ba49d8e38f1a63ed6cb3921090f93a426155219978bf0676b02e69aaed7`.
- P-A replayable: 30 fixtures / 141 cuts; digest `817234d9c762695d97ca117c2c0cb76b6f16bd0e8d105f769dfb5772e892399e`.
- W05: 87 fixtures / 116 cuts; digest `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a`.
- SHA-256 dos JSONs Linux/Windows, respectivamente: P-A trace `5f21c5c3e741a7b22b9fc4824386c10085b69c9d02fe07f3b08280be7376d26e`; P-A replayable `5b34f51c350538aa184242a55b5c4014ee65c263747f572bed1d8414fdecae42`; W05 `136423fabadc40413b3481d18484004f40e313e9447aee76351835073a0189b9`. Os arquivos correspondentes são byte-idênticos entre plataformas.

**Disposição:** FUP-01 permanece **PARTIAL**, não por ausência de novos testes para essas duas linhas T15, mas porque as fronteiras NOT COMPARABLE, CANDIDATE-LOCAL e UNKNOWN/BLOCKED não são equivalências e dependem de aceitação explícita ou evidência pertencente a outros contratos. Nenhum gate é promovido por este addendum.


## 19. SHA-256 dos corpora no rerun 9abb33f (09/12/2026)

CI [#48312641430](https://github.com/leonardo201800478/SUN/actions/runs/48312641430) — SUCCESS no HEAD `9abb33f44f46c6ac532bdb71a906ec9b50406730`. Este registro supersede os SHA-256 do §18, que pertencem aos artefatos da execução anterior 4b1dc24; os digests lógicos e as contagens permaneceram estáveis.

| Corpus | Linux artifact | Windows artifact | Fixtures / cuts | Digest lógico | SHA-256 JSON (ambas as plataformas) |
|---|---:|---:|---:|---|---|
| P-A trace | 16291066182 | 16290196324 | 199 / 1.660 | `bdc83ba49d8e38f1a63ed6cb3921090f93a426155219978bf0676b02e69aaed7` | `4eabb44015833016610b4b3aa652e4d9dbca2fa651a19bbdbcea18c3d671e5f9` |
| P-A replayable | 16290316268 | 16291006745 | 30 / 141 | `817234d9c762695d97ca1172e892399e` | `293a754e4809e77b8703ed3c9137365443cbec0193a8c169fddff943809b1e43` |
| W05 crosswalk | 16290861184 | 16290196320 | 87 / 116 | `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a` | `7b999e861d8bc845868bb1d0cd57b13293771f60deb99900ed2116d9c3ec9903` |

Os três pares foram baixados dos artefatos do Actions e comparados byte a byte; cada par é idêntico e declara `git_head=9abb33f44f46c6ac532bdb71a906ec9b50406730`. As quatro divergências replayable W06/W07/W09 continuam preservadas. Nenhuma divergência foi normalizada ou promovida a equivalência.

A mudança de SHA-256 entre campanhas não é divergência de corpus: os digests lógicos, quantidades e igualdade binária intra-campanha foram confirmados. O SHA-256 identifica os bytes JSON da execução específica.

## 20. Corpora do rerun no HEAD e603087 (09/12/2026)

CI [#48332327912](https://github.com/leonardo201800478/SUN/actions/runs/48332327912) — SUCCESS. Esta seção supersede os SHA-256 do §19 para o rerun mais recente; os valores anteriores permanecem históricos.

| Corpus | Linux artifact | Windows artifact | Fixtures / cuts | Digest lógico | SHA-256 JSON (ambas as plataformas) |
|---|---:|---:|---:|---|---|
| P-A trace | 16299596514 | 16299816161 | 199 / 1.660 | `bdc83ba49d8e38f1a63ed6cb3921090f93a426155219978bf0676b02e69aaed7` | `bc46b587657cbe86f8612918777ab59a53acd099aa08a62dffd67e2301b8d134` |
| P-A replayable | 16299331882 | 16299237108 | 30 / 141 | `817234d9c762695d97ca1172e892399e` | `eb14ba9bd12af90e3b6dee19af9bc21a67ba29f290ca20fe2bcac500fd02ec9e` |
| W05 crosswalk | 16297469495 | 16299691470 | 87 / 116 | `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a` | `1a00e472703428459aaa268b7a4c10f0279bb2a7728fc696337bb8b36ee8e0cf` |

Os três pares foram baixados e comparados byte a byte; cada par é idêntico e declara `git_head=e603087d37842b95fabfdbc87a12add6e36649df`. Digests lógicos e contagens permanecem estáveis entre as campanhas 4b1dc24, 9abb33f e e603087. As quatro divergências replayable W06/W07/W09 permanecem preservadas. A variação de SHA-256 entre campanhas corresponde aos bytes JSON e não a divergência intra-campanha.

## 21. Corpora no HEAD e2cdeeb (09/12/2026)

CI [#48333343949](https://github.com/leonardo201800478/SUN/actions/runs/48333343949) — SUCCESS.

| Corpus | Linux artifact | Windows artifact | Fixtures / cuts | Digest lógico | SHA-256 JSON (ambas as plataformas) |
|---|---:|---:|---:|---|---|
| P-A trace | 16298054325 | 16300177910 | 199 / 1.660 | `bdc83ba49d8e38f1a63ed6cb3921090f93a426155219978bf0676b02e69aaed7` | `8be01a0bd49fb61d20edda1473620def22cdd3b0ed2f3665ab08f2e9147600b9` |
| P-A replayable | 16300592277 | 16300502636 | 30 / 141 | `817234d9c762695d97ca1172e892399e` | `b6a1a1c1fc053d623cd76638b2f9cce2a04abd82b9928f281b31a3fbff466cc3` |
| W05 crosswalk | 16298288584 | 16298253699 | 87 / 116 | `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a` | `4655635f19cb601ffb6f0043f80baa3d84a4836fda826270be67f1cf9e8ca4f8` |

Cada par foi baixado e comparado byte a byte: igualdade confirmada e `git_head=e2cdeebfd23008a9b885b3fe59ddde20f496af63` em ambos. Digests e contagens mantêm-se; W06/W07/W09 divergentes permanecem explicitamente preservados.


### FUP-01 — microstep chain follow-up (separate functional coverage)

- **P-A/R2:** `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2` validates the chain against the independent R2 oracle.
- **P-D/P-A:** `test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically` validates the same chain with P-A as comparator; it is not an independent R2 differential.
- Both execute at one exact instant with `max_microsteps=2`: `current_microstep=0 → child=1`, then `current_microstep=1 → child=2`. A third request with `current_microstep=2` must return exactly `ResourceExhausted` and preserve the identical input-state object and full state.
- Both tests run in the full R3 functional suite. They are deliberately excluded from the seven-test W05 lifecycle corpus; the emitter records the separate functional mapping in its metadata.
- This is functional prototype evidence only. It does not establish physical SMS delta-cycle ordering or a C16 performance result.


## 22. Historical W05 microstep-chain run — CI #48409063344 (09/12/2026)

CI [#48409063344](https://github.com/leonardo201800478/SUN/actions/runs/48409063344) validated SHA `b917a2b634b116013ae335f4ac89e832706a37ae` with an eight-test W05 corpus (88 fixtures, 117 cuts), including the `schedule_microstep` chain test. The Linux and Windows artifacts were byte-identical.

**Historical limitation:** this corpus composition is superseded for the current W05 lifecycle definition. The current Roadmap requires `schedule_microstep` to remain separate from the seven-test W05 lifecycle corpus (AUD-W05-01). The run also executed Linux runtime tests, which the current `main` policy no longer permits for new validation. Preserve the run and its hashes as historical evidence only; do not use it as the current W05 lifecycle corpus or transfer its checks to a reconciled SHA.

## 23. AUD-W05-01/02 — separate microstep coverage and chain boundary (10/12/2026)

- **AUD-W05-01:** the W05 lifecycle corpus remains exactly seven selected lifecycle tests and seven shared operations. `schedule_microstep` is a separate functional operation, not a missing eighth lifecycle operation. The emitter records its separate R2→P-A and P-A→P-D test mapping in `scope.separate_functional_coverage.schedule_microstep`, with `corpus_inclusion=EXCLUDED_BY_DESIGN` and `performance_measurement=NOT_MEASURED`.
- **AUD-W05-02 / P-A↔R2:** `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2` exercises `current_microstep=0 → child=1 → current_microstep=1 → child=2` with `max_microsteps=2`; the next request must return `ResourceExhausted` and preserve the identical input state.
- **AUD-W05-02 / P-D↔P-A:** `test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically` exercises the same chain and exact rejection, comparing P-D with P-A only.
- Both chain tests belong to the full R3 functional suite, not the seven-test W05 lifecycle corpus. Neither creates a C16 performance claim.
- New validation must use the normative Windows x64 runner only. No new runtime Linux test or benchmark is authorized by this follow-up.
- **CI [#48562742052](https://github.com/leonardo201800478/SUN/actions/runs/48562742052) — SUCCESS** on the exact code/test HEAD `982d322be9c0295d6c69130481ae7c0e0c4e10d4`, Windows x64 only. The full R3 validation suite ran **234 tests** and returned OK; the W05 emitter ran **7 tests**, producing **87 fixtures / 116 cuts** (33 differential, 83 property), `all_equal=true`, trace digest `0acbb725545a736be79498daa7da970419ac4645d4a4d6ecd678dd64e78efd3a`.
- W05 artifact: ID `16413496863`; JSON SHA-256 `5ee4bfae9bb923292f87e832bccc11ded324db2951f32adc41a831e7927fc00a`; ZIP SHA-256 `960e458012a5d9196fa57d47872fbe7ac3908688b7a2145c52009813408efb1f`. JSON `git_head` matches `982d322be9c0295d6c69130481ae7c0e0c4e10d4`; metadata confirms `schedule_microstep.corpus_inclusion=EXCLUDED_BY_DESIGN`.
- P-A canonical trace: 200 fixtures / 1,663 cuts, digest `7e207027dc8fd7ebf67b39e8c81c8be6ff5c39187d1dc4af2d422c8ca706878d`. P-A replayable corpus: 30 fixtures / 141 operations, digest `817234d9c762695d97ca117c2c0cb76b6f16bd0e8d105f769dfb5772e892399e`; four W06/W07/W09 divergences remain explicit.
- Benchmark matrices completed as synthetic experiments: P-A baseline 75 points, deadlines 180, causal 30; P-A W06/W07/W08/W09 24/12/10/20 points; paired P-D/P-E 40 points. CPU-time measurements were `SKIPPED_COARSE_RESOLUTION`; these are not production-performance claims.
- Change-impact, documentation patch hygiene, R3 prototype tests and Windows x64 quality/unit meta-gate: PASS. R2 full-suite, Rust workspace, PowerShell, PSG, V1 isolation and workflow validation: SKIPPED, not PASS. No Linux runtime was executed.


**Disposition:** AUD-W05-01/02 have explicit implementation and metadata candidates. FUP-01 remains PARTIAL pending exact-HEAD Windows x64 validation and review of the remaining documented limits. R3 remains HOLD / NOT APPROVED; R4 NOT STARTED; R5 NOT APPROVED; NO CANDIDATE SELECTED.
