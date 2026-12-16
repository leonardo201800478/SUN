//! Complete-set admission frontier calculation for CHRONOS.
//!
//! This module is deliberately a pure preflight primitive. Callers provide the
//! profile-declared participant set for one admission class and exact progress
//! values already converted to the active common timeline. No partial maximum
//! is returned when a participant is absent or a conversion is indeterminate.
//!
//! Profile registry/provenance, clock conversion, publication admission, and
//! watermark lifecycle remain separate integration work. Cancellation and
//! replacement tokens are issued only after the complete-set A(E) preflight;
//! this module does not select an agenda or enable unrelated blocked operations.

use crate::{AdmittedCancellation, TemporalIdentity};
use sun_chronos_time::MachineTime;

/// Profile-owned participant class whose complete set is required for A(E).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionClass {
    DeadlinePublish,
    DeadlineCancel,
    DeadlineReplace,
}

/// Why a participant's local progress could not be converted exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressConversionError {
    InvalidRatio,
    ProfileMismatch,
    Overflow,
    PhaseUnavailable,
    InvalidClockHistory,
}

/// One participant's progress, already converted to common virtual time.
///
/// A failed conversion is carried explicitly so the coordinator can reject
/// admission as indeterminate instead of silently omitting that participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticipantProgress {
    owner: u64,
    common_progress: Result<MachineTime, ProgressConversionError>,
}

impl ParticipantProgress {
    pub const fn converted(owner: u64, common_progress: MachineTime) -> Self {
        Self {
            owner,
            common_progress: Ok(common_progress),
        }
    }

    pub const fn unconvertible(owner: u64, reason: ProgressConversionError) -> Self {
        Self {
            owner,
            common_progress: Err(reason),
        }
    }

    pub const fn owner(self) -> u64 {
        self.owner
    }

    pub const fn common_progress(self) -> Result<MachineTime, ProgressConversionError> {
        self.common_progress
    }
}

/// Complete input to the pure A(E) calculation.
///
/// `expected_participants` is the participant set declared for `class` by
/// the active profile. `participants` contains the observed progress for
/// those owners. Every progress value must already be converted exactly to
/// the same common timeline. The optional watermark is also on that timeline.
#[derive(Debug, Clone, Copy)]
pub struct AdmissionInput<'a> {
    class: AdmissionClass,
    owner: u64,
    expected_participants: &'a [u64],
    participants: &'a [ParticipantProgress],
    watermark: Option<MachineTime>,
}

impl<'a> AdmissionInput<'a> {
    pub const fn new(
        class: AdmissionClass,
        owner: u64,
        expected_participants: &'a [u64],
        participants: &'a [ParticipantProgress],
        watermark: Option<MachineTime>,
    ) -> Self {
        Self {
            class,
            owner,
            expected_participants,
            participants,
            watermark,
        }
    }
}

/// Why a complete admission frontier could not be produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionError {
    /// The class is undeclared/empty, omits its direct owner, or lacks a
    /// required participant. No partial maximum is exposed.
    Blocked,
    /// The declaration or observation contains duplicate/undeclared owners.
    InvalidInput,
    /// The request is at or behind the complete admission frontier.
    LateInput,
    /// A required participant cannot be compared on the common timeline.
    IndeterminateCausalOrder {
        owner: u64,
        reason: ProgressConversionError,
    },
}

/// A(E): the maximum of every declared participant's converted progress and
/// the global watermark, when present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionFrontier {
    class: AdmissionClass,
    owner: u64,
    value: MachineTime,
    participant_count: usize,
    watermark_contributed: bool,
}

impl AdmissionFrontier {
    pub const fn class(self) -> AdmissionClass {
        self.class
    }

    pub const fn owner(self) -> u64 {
        self.owner
    }

    pub const fn value(self) -> MachineTime {
        self.value
    }

    pub const fn participant_count(self) -> usize {
        self.participant_count
    }

    pub const fn watermark_contributed(self) -> bool {
        self.watermark_contributed
    }
}

/// Calculate A(E) only after validating the complete class-specific set.
///
/// Validation is structural first, then completeness, then conversion. This
/// prevents an invalid or missing participant from being hidden by a maximum
/// computed over only the values that happened to be available.
pub fn calculate_admission_frontier(
    input: AdmissionInput<'_>,
) -> Result<AdmissionFrontier, AdmissionError> {
    let expected = input.expected_participants;

    if expected.is_empty() || !expected.contains(&input.owner) {
        return Err(AdmissionError::Blocked);
    }

    for (index, owner) in expected.iter().enumerate() {
        if expected[..index].contains(owner) {
            return Err(AdmissionError::InvalidInput);
        }
    }

    for (index, participant) in input.participants.iter().enumerate() {
        if input.participants[..index]
            .iter()
            .any(|prior| prior.owner == participant.owner)
            || !expected.contains(&participant.owner)
        {
            return Err(AdmissionError::InvalidInput);
        }
    }

    if expected
        .iter()
        .any(|owner| !input.participants.iter().any(|item| item.owner == *owner))
    {
        return Err(AdmissionError::Blocked);
    }

    let mut maximum = None;
    for owner in expected {
        let Some(participant) = input.participants.iter().find(|item| item.owner == *owner) else {
            return Err(AdmissionError::Blocked);
        };
        let progress = participant.common_progress.map_err(|reason| {
            AdmissionError::IndeterminateCausalOrder {
                owner: *owner,
                reason,
            }
        })?;
        maximum = Some(maximum.map_or(progress, |current: MachineTime| current.max(progress)));
    }

    let Some(mut value) = maximum else {
        return Err(AdmissionError::Blocked);
    };
    let mut watermark_contributed = false;
    if let Some(watermark) = input.watermark.filter(|watermark| *watermark >= value) {
        value = watermark;
        watermark_contributed = true;
    }

    Ok(AdmissionFrontier {
        class: input.class,
        owner: input.owner,
        value,
        participant_count: expected.len(),
        watermark_contributed,
    })
}

fn admit_deadline_mutation(
    input: AdmissionInput<'_>,
    expected_class: AdmissionClass,
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
) -> Result<AdmittedCancellation, AdmissionError> {
    if input.class != expected_class || input.owner != identity.owner {
        return Err(AdmissionError::InvalidInput);
    }

    let frontier = calculate_admission_frontier(input)?;
    if at <= frontier.value() {
        return Err(AdmissionError::LateInput);
    }

    Ok(AdmittedCancellation::new(identity, at, microstep))
}

/// Admit a cancellation only when its causal instant is strictly later than
/// A(E) for the complete profile-declared `deadline_cancel` participant set.
/// The returned proof can be consumed by `DeadlineBook::request_cancel`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "token issuance remains internal until BUS-A07 profile provenance is wired"
    )
)]
pub(crate) fn admit_deadline_cancellation(
    input: AdmissionInput<'_>,
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
) -> Result<AdmittedCancellation, AdmissionError> {
    admit_deadline_mutation(
        input,
        AdmissionClass::DeadlineCancel,
        identity,
        at,
        microstep,
    )
}

/// Admit a replacement using the independent profile-declared
/// `deadline_replace` participant set; it does not compose cancel/publish sets.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "token issuance remains internal until BUS-A07 profile provenance is wired"
    )
)]
pub(crate) fn admit_deadline_replacement(
    input: AdmissionInput<'_>,
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
) -> Result<AdmittedCancellation, AdmissionError> {
    admit_deadline_mutation(
        input,
        AdmissionClass::DeadlineReplace,
        identity,
        at,
        microstep,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(ticks: u128) -> MachineTime {
        MachineTime::from_ticks(ticks)
    }

    fn input<'a>(
        class: AdmissionClass,
        owner: u64,
        expected: &'a [u64],
        participants: &'a [ParticipantProgress],
        watermark: Option<MachineTime>,
    ) -> AdmissionInput<'a> {
        AdmissionInput::new(class, owner, expected, participants, watermark)
    }

    #[test]
    fn frontier_uses_every_participant_and_the_later_watermark() {
        let expected = [1, 2, 3];
        let participants = [
            ParticipantProgress::converted(2, time(20)),
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(3, time(15)),
        ];

        let frontier = calculate_admission_frontier(input(
            AdmissionClass::DeadlineCancel,
            1,
            &expected,
            &participants,
            Some(time(25)),
        ))
        .unwrap();

        assert_eq!(frontier.value(), time(25));
        assert_eq!(frontier.class(), AdmissionClass::DeadlineCancel);
        assert_eq!(frontier.owner(), 1);
        assert_eq!(frontier.participant_count(), 3);
        assert!(frontier.watermark_contributed());
    }

    #[test]
    fn frontier_uses_maximum_participant_progress_when_watermark_is_behind() {
        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
        ];

        let frontier = calculate_admission_frontier(input(
            AdmissionClass::DeadlinePublish,
            1,
            &expected,
            &participants,
            Some(time(12)),
        ))
        .unwrap();

        assert_eq!(frontier.value(), time(20));
        assert!(!frontier.watermark_contributed());
    }

    #[test]
    fn participant_permutation_does_not_change_the_frontier() {
        let expected = [1, 2, 3];
        let left = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(30)),
            ParticipantProgress::converted(3, time(20)),
        ];
        let right = [
            ParticipantProgress::converted(3, time(20)),
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(30)),
        ];

        let a = calculate_admission_frontier(input(
            AdmissionClass::DeadlineReplace,
            2,
            &expected,
            &left,
            None,
        ))
        .unwrap();
        let b = calculate_admission_frontier(input(
            AdmissionClass::DeadlineReplace,
            2,
            &expected,
            &right,
            None,
        ))
        .unwrap();

        assert_eq!(a, b);
    }

    #[test]
    fn empty_or_ownerless_class_is_blocked() {
        let participants = [ParticipantProgress::converted(1, time(10))];
        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlinePublish,
                1,
                &[],
                &participants,
                None,
            )),
            Err(AdmissionError::Blocked)
        );

        let expected = [2];
        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlinePublish,
                1,
                &expected,
                &participants,
                None,
            )),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn missing_participant_blocks_without_returning_a_partial_maximum() {
        let expected = [1, 2, 3];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(99)),
        ];

        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlineCancel,
                1,
                &expected,
                &participants,
                Some(time(5)),
            )),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn invalid_conversion_is_indeterminate_not_omitted() {
        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::unconvertible(2, ProgressConversionError::PhaseUnavailable),
        ];

        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlineCancel,
                1,
                &expected,
                &participants,
                None,
            )),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: 2,
                reason: ProgressConversionError::PhaseUnavailable,
            })
        );
    }

    #[test]
    fn duplicate_declarations_or_observations_are_invalid() {
        let duplicate_expected = [1, 1];
        let one = [ParticipantProgress::converted(1, time(10))];
        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlinePublish,
                1,
                &duplicate_expected,
                &one,
                None,
            )),
            Err(AdmissionError::InvalidInput)
        );

        let expected = [1];
        let duplicate_observed = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(1, time(20)),
        ];
        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlinePublish,
                1,
                &expected,
                &duplicate_observed,
                None,
            )),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn undeclared_observation_is_invalid() {
        let expected = [1];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
        ];

        assert_eq!(
            calculate_admission_frontier(input(
                AdmissionClass::DeadlinePublish,
                1,
                &expected,
                &participants,
                None,
            )),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn cancellation_admission_uses_all_participants_and_watermark_before_mutation() {
        use crate::{
            DeadlineBook, DeadlineRegistration, DeadlineStatus, OwnedDeadline, TemporalIdentity,
        };

        let identity = TemporalIdentity {
            owner: 1,
            id: 7,
            generation: 1,
        };
        let mut book = DeadlineBook::new(4, 4, 4);
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity,
            at: time(50),
        }))
        .unwrap();

        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(30)),
        ];
        let token = admit_deadline_cancellation(
            input(
                AdmissionClass::DeadlineCancel,
                1,
                &expected,
                &participants,
                Some(time(25)),
            ),
            identity,
            time(31),
            None,
        )
        .unwrap();

        book.request_cancel(token).unwrap();
        assert_eq!(book.status(identity), Some(DeadlineStatus::CancelPending));
    }

    #[test]
    fn cancellation_at_or_before_frontier_is_late_and_does_not_mutate_book() {
        use crate::{
            DeadlineBook, DeadlineRegistration, DeadlineStatus, OwnedDeadline, TemporalIdentity,
        };

        let identity = TemporalIdentity {
            owner: 1,
            id: 8,
            generation: 1,
        };
        let mut book = DeadlineBook::new(4, 4, 4);
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity,
            at: time(60),
        }))
        .unwrap();

        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(30)),
        ];
        let result = admit_deadline_cancellation(
            input(
                AdmissionClass::DeadlineCancel,
                1,
                &expected,
                &participants,
                Some(time(25)),
            ),
            identity,
            time(30),
            None,
        );

        assert_eq!(result, Err(AdmissionError::LateInput));
        assert_eq!(book.status(identity), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.pending_cancellations(), 0);
    }

    #[test]
    fn cancellation_requires_its_own_complete_class_and_valid_conversions() {
        let identity = TemporalIdentity {
            owner: 1,
            id: 9,
            generation: 1,
        };
        let expected = [1, 2, 3];
        let incomplete = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
        ];
        assert_eq!(
            admit_deadline_cancellation(
                input(
                    AdmissionClass::DeadlineCancel,
                    1,
                    &expected,
                    &incomplete,
                    None,
                ),
                identity,
                time(30),
                None,
            ),
            Err(AdmissionError::Blocked)
        );

        let unconvertible = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
            ParticipantProgress::unconvertible(3, ProgressConversionError::ProfileMismatch),
        ];
        assert_eq!(
            admit_deadline_cancellation(
                input(
                    AdmissionClass::DeadlineCancel,
                    1,
                    &expected,
                    &unconvertible,
                    None,
                ),
                identity,
                time(30),
                None,
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: 3,
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn replacement_uses_deadline_replace_class_and_keeps_book_transition_atomic() {
        use crate::{
            DeadlineBook, DeadlineRegistration, DeadlineStatus, OwnedDeadline, TemporalIdentity,
        };

        let identity = TemporalIdentity {
            owner: 1,
            id: 10,
            generation: 1,
        };
        let successor = TemporalIdentity {
            generation: 2,
            ..identity
        };
        let mut book = DeadlineBook::new(4, 4, 4);
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity,
            at: time(50),
        }))
        .unwrap();

        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
        ];
        let token = admit_deadline_replacement(
            input(
                AdmissionClass::DeadlineReplace,
                1,
                &expected,
                &participants,
                None,
            ),
            identity,
            time(30),
            None,
        )
        .unwrap();
        book.replace(
            token,
            DeadlineRegistration::new(OwnedDeadline {
                identity: successor,
                at: time(70),
            }),
        )
        .unwrap();

        assert_eq!(book.status(identity), Some(DeadlineStatus::Superseded));
        assert_eq!(book.status(successor), Some(DeadlineStatus::Scheduled));
    }

    #[test]
    fn mutation_admission_rejects_wrong_class_or_direct_owner() {
        let identity = TemporalIdentity {
            owner: 1,
            id: 11,
            generation: 1,
        };
        let expected = [1, 2];
        let participants = [
            ParticipantProgress::converted(1, time(10)),
            ParticipantProgress::converted(2, time(20)),
        ];

        assert_eq!(
            admit_deadline_cancellation(
                input(
                    AdmissionClass::DeadlineReplace,
                    1,
                    &expected,
                    &participants,
                    None,
                ),
                identity,
                time(30),
                None,
            ),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            admit_deadline_cancellation(
                input(
                    AdmissionClass::DeadlineCancel,
                    2,
                    &expected,
                    &participants,
                    None,
                ),
                identity,
                time(30),
                None,
            ),
            Err(AdmissionError::InvalidInput)
        );
    }
}
