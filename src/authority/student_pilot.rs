// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a student pilot may do, and where they stand against each
//! requirement for it, as an authority answers them
//! ([`student_pilot_privileges`](super::LicensingAuthority::student_pilot_privileges)).
//!
//! Annex 1 (2.2.1) gives the words: a "student pilot" meets "requirements",
//! and is granted "privileges". [`RequirementResult`], [`PilotDetail`],
//! [`StudentPilotPrivilege::records_cannot_show`] and the "limit" of a
//! [`SoloFlightTimeLimit`] are the kernel's own words, which no regulation
//! uses, as decided on
//! [logbook-shared-kernel#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).

use icao_shared_kernel::{AircraftType, FlightDuration};
use time::Date;

use super::{CurrencyResult, PrivilegeId, PrivilegePart, RequirementId, TermId};
use crate::entry::AuthoritySpecificInformation;

/// One thing a student pilot may do, in the authority's words, split into its
/// parts, with the result of every requirement they rest on. A part is met
/// when every requirement it names is met
/// ([`RequirementResult::is_met`]), as for a [`Privilege`](super::Privilege)'s.
/// That never says the pilot may go: there is also
/// [`records_cannot_show`](StudentPilotPrivilege::records_cannot_show). The
/// host shows it wherever it shows the requirements themselves, whether they
/// are met or not; a summary that leaves it out must not read as approval.
///
/// What a host may rely on, which the authority keeps and nothing checks:
/// there is at least one part; every id in a part's `rests_on` is one of
/// `requirements`; and each of `requirements` is given once, and is in at
/// least one part.
///
/// Non-exhaustive, and built with [`StudentPilotPrivilege::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StudentPilotPrivilege {
    pub id: PrivilegeId,
    /// Its name, in the authority's words.
    pub name: String,
    /// The regulation that authorises it.
    pub regulation: &'static str,
    /// What must also hold that the records cannot show, in the authority's
    /// words: that a flight instructor approves and supervises each flight
    /// (CASR 1998 reg 61.112(1)(c)), say. The host shows it wherever it shows
    /// the requirements themselves, whether they are met or not; a summary
    /// that leaves it out must not read as approval. The authority never
    /// leaves it blank, which nothing checks. The name is the kernel's own, as
    /// decided on
    /// [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).
    pub records_cannot_show: String,
    /// Its parts, at least one: the kinds of solo flight an operator assesses
    /// a student pilot for (CASR 1998 reg 61.1225(4) and (5)), say.
    pub parts: Vec<PrivilegePart>,
    /// Every requirement its parts rest on, each once, with its result.
    pub requirements: Vec<StudentPilotRequirement>,
}

impl StudentPilotPrivilege {
    pub fn new(
        id: PrivilegeId,
        name: impl Into<String>,
        regulation: &'static str,
        records_cannot_show: impl Into<String>,
        parts: Vec<PrivilegePart>,
        requirements: Vec<StudentPilotRequirement>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            regulation,
            records_cannot_show: records_cannot_show.into(),
            parts,
            requirements,
        }
    }
}

/// One requirement a student pilot must meet, in the authority's words, and
/// where the pilot stands against it.
///
/// Non-exhaustive, and built with [`StudentPilotRequirement::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StudentPilotRequirement {
    /// Not the id of any of the authority's
    /// [`requirements`](super::LicensingAuthority::requirements).
    pub id: RequirementId,
    /// Its name, in the regulation's words.
    pub name: String,
    /// What meets it, in the authority's words.
    pub description: String,
    /// The regulation that sets it.
    pub regulation: &'static str,
    pub result: RequirementResult,
    /// What the result leaves out, in the authority's words: an exception to
    /// the requirement, or another medical that may serve, say. Set with
    /// [`with_note`](StudentPilotRequirement::with_note).
    pub note: Option<String>,
}

impl StudentPilotRequirement {
    /// A requirement with no note.
    pub fn new(
        id: RequirementId,
        name: impl Into<String>,
        description: impl Into<String>,
        regulation: &'static str,
        result: RequirementResult,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            description: description.into(),
            regulation,
            result,
            note: None,
        }
    }

    /// The requirement, with what its result leaves out: see
    /// [`note`](StudentPilotRequirement::note). A blank note is no note: the
    /// field is `None`.
    pub fn with_note(self, note: impl Into<String>) -> Self {
        Self {
            note: Some(note.into()).filter(|note| !note.trim().is_empty()),
            ..self
        }
    }
}

/// Whether a requirement, a student pilot's or one for the grant of a licence
/// ([`RequirementForGrant`](super::RequirementForGrant)), is met, by what the
/// pilot records to meet it, so that the host can say what to do without
/// reading an authority's ids. The name is the kernel's own, as decided on
/// [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).
///
/// Non-exhaustive, so that a kind of result an authority needs later is not a
/// breaking change: a host shows one it does not know by
/// [`is_met`](RequirementResult::is_met) alone.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RequirementResult {
    /// It rests on a detail of the pilot.
    Pilot { detail: PilotDetail, met: bool },
    /// It rests on an assessment passed.
    Assessment {
        /// Over every assessment that counts. Where one counts only for the
        /// type of aircraft it was in, that is only those whose type can be
        /// listed in `by_type`: one in an aircraft with no type designator
        /// (`ZZZZ`), or in a device, is left out. So with no type listed the
        /// result is not current. The authority keeps this, and nothing
        /// checks it.
        result: CurrencyResult,
        /// Where an assessment counts only for the type of aircraft it was in
        /// (CASR 1998 reg 61.115(1)(a), "in the same type of aircraft"): each
        /// type with a result that is current, once. When it is not empty the
        /// host shows the types, since the requirement being met does not
        /// cover a type that is not listed.
        ///
        /// Empty beside a `result` that is current: the assessment is not
        /// limited by type. An authority that limits it in another way than
        /// by type designator leaves this empty too, and states the limit in
        /// the requirement's [`note`](StudentPilotRequirement::note).
        by_type: Vec<(AircraftType, CurrencyResult)>,
        /// The answers to the authority's questions that say an assessment is
        /// of this kind, whether it was passed or not: at least one, as the
        /// current version of the questions stores them. The host opens the
        /// form with them, and finds the assessments of this kind by them
        /// ([`AuthoritySpecificInformation::holds_answers`]).
        answers: AuthoritySpecificInformation,
    },
    /// It limits solo flight time.
    SoloFlightTime(SoloFlightTimeLimit),
    /// It is one that the pilot records as met, with a date: an aeronautical
    /// knowledge examination passed (CASR 1998 reg 61.475(2)(a)), or general
    /// English language proficiency (reg 61.265), say. It is met only if it has
    /// a `date`. A demonstration of skill (a flight test) is an
    /// [`Assessment`](RequirementResult::Assessment), and hours and age are
    /// never this: they are worked out.
    ///
    /// Non-exhaustive, and built with [`RequirementResult::recordable`], so
    /// that a field added later is not a breaking change: a level, say. A host
    /// matches it with `..`.
    #[non_exhaustive]
    Recordable {
        /// One of the authority's
        /// [`recordable_requirements`](super::LicensingAuthority::recordable_requirements),
        /// which the host records with its date
        /// ([`RequirementMet`](super::RequirementMet)). The host finds its
        /// [`kind`](super::RecordableRequirement::kind) there.
        id: TermId,
        /// The day the whole requirement was met
        /// ([`RequirementMet::date`](super::RequirementMet::date)),
        /// by the day asked about. `None`: none is recorded, or none that the
        /// authority still counts, which the requirement's note then says.
        date: Option<Date>,
    },
    /// It is a minimum of flight time to have completed: "completed at least 25
    /// hours of flight time as pilot" (CASR 1998 reg 61.475(2)(d)), say. The
    /// requirement's name says which flight time. Unlike a
    /// [`SoloFlightTime`](RequirementResult::SoloFlightTime) limit, it is there
    /// to be reached.
    FlightTime {
        /// What counts towards it, which may be more than is required.
        completed: FlightDuration,
        required: FlightDuration,
    },
}

impl RequirementResult {
    /// The result of a requirement that the pilot records as met
    /// ([`Recordable`](RequirementResult::Recordable)), by the authority's `id`
    /// for it: met on `date`, or not met if that is `None`. An authority in
    /// another crate builds the variant with this, as it is non-exhaustive.
    pub fn recordable(id: TermId, date: Option<Date>) -> Self {
        Self::Recordable { id, date }
    }

    /// Whether the requirement is met.
    ///
    /// An [`Assessment`](RequirementResult::Assessment) is met while its
    /// `result` is current. Where one counts only for the type of aircraft it
    /// was in, that means in at least one type listed in its `by_type`, and
    /// not in any type that is not listed there. Met with none listed, it is
    /// not limited by type, unless the requirement's
    /// [`note`](StudentPilotRequirement::note) states another limit.
    ///
    /// A [`Recordable`](RequirementResult::Recordable) one is met when it has a
    /// date, and a [`FlightTime`](RequirementResult::FlightTime) once exactly
    /// what is required is completed.
    pub fn is_met(&self) -> bool {
        match self {
            Self::Pilot { met, .. } => *met,
            Self::Assessment { result, .. } => result.is_current(),
            Self::SoloFlightTime(limit) => limit.is_met(),
            Self::Recordable { date, .. } => date.is_some(),
            Self::FlightTime {
                completed,
                required,
            } => completed >= required,
        }
    }
}

/// Which of the pilot's details a requirement rests on, so that the host can
/// lead the pilot to where it is recorded. The name is the kernel's own, as
/// decided on
/// [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).
///
/// Non-exhaustive, so that a detail an authority needs later is not a
/// breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PilotDetail {
    /// The number the authority knows the pilot by
    /// ([`reference_number`](super::LicensingAuthority::reference_number)).
    ReferenceNumber,
    DateOfBirth,
    /// A medical the pilot holds ([`HeldMedical`](super::HeldMedical)).
    Medical,
}

/// Solo flight time used of the most allowed since a day: since the last dual
/// flight check passed (CASR 1998 reg 61.115(1)(b)), say. "Solo flight time"
/// is Annex 1's (1.1); "limit" is the kernel's own word, as decided on
/// [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoloFlightTimeLimit {
    /// The day it counts from. `None`: nothing has started it, so it is not
    /// met.
    pub since: Option<Date>,
    pub used: FlightDuration,
    pub limit: FlightDuration,
}

impl SoloFlightTimeLimit {
    /// The limit less what is used, never below zero.
    pub fn left(&self) -> FlightDuration {
        let left = self.limit.total_minutes() - self.used.total_minutes();
        FlightDuration::new(left.max(0)).expect("never below zero")
    }

    /// Whether it has started and some time is left. With exactly the limit
    /// used it is not met, as any flight would exceed it.
    pub fn is_met(&self) -> bool {
        self.since.is_some() && self.used < self.limit
    }
}
