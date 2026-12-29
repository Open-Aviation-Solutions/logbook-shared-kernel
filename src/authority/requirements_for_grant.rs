// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a licence requires before it is granted, and how far the pilot has
//! got, as an authority answers it
//! ([`requirements_for_grant`](super::LicensingAuthority::requirements_for_grant)),
//! and those of its requirements that the pilot records as met, with a date.
//!
//! "Requirements for grant" is Part 61's heading (CASR 1998 regs 61.475 and
//! 61.515, say), as decided on
//! [logbook-shared-kernel#94](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/94).
//! Annex 1's is "requirements for the issue of the licence" (2.3.1, say).
//!
//! Three things here are easily confused:
//!
//! - a [`RequirementForGrant`] is a row: any one of a licence's requirements,
//!   met or not, whatever its result rests on;
//! - a [`RecordableRequirement`] is one that the pilot records as met, with a
//!   date, as the authority lists it: an aeronautical knowledge examination
//!   (CASR 1998 reg 61.475(2)(a)), or general English language proficiency
//!   (regs 61.160(b)(iii) and 61.265), say. A row for one has a
//!   [`RequirementResult::Recordable`];
//! - a [`RequirementMet`] is one of those that the pilot has recorded.
//!
//! What is worked out from the logbook, the medical or the date of birth
//! (hours, age) is only ever a row, and never one of the other two. Nor is a
//! demonstration of skill (Annex 1, 2.1.6 and 2.7.1): a flight test is an
//! [`Assessment`](crate::entry::Assessment) on its flight, and a requirement for
//! it is a [`RequirementResult::Assessment`].
//!
//! "Requirement met" and "recordable" are the kernel's own words, from the same
//! issue. No regulation has a word for an examination and language proficiency
//! together, so the host shows the authority's name for each.

use time::Date;

use super::{RequirementId, RequirementResult, TermId};

/// Identifies one licence's requirements for grant. The authority's, stable
/// and opaque. It is not the id of the title of licence: one title may be
/// granted with different requirements for each category of aircraft.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequirementsForGrantId(String);

impl RequirementsForGrantId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One licence's requirements for grant, in the authority's words, each with
/// its result.
///
/// Every requirement being met never says that the licence will be granted,
/// or that the pilot may take the flight test: there is also
/// [`records_cannot_show`](RequirementsForGrant::records_cannot_show). The
/// host shows it wherever it shows the requirements themselves, whether they
/// are met or not; a summary that leaves it out must not read as approval.
///
/// Non-exhaustive, and built with [`RequirementsForGrant::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequirementsForGrant {
    pub id: RequirementsForGrantId,
    /// The licence's name, in the authority's words, with the category of
    /// aircraft where the requirements are for one: "Recreational pilot
    /// licence (aeroplane)", say.
    pub name: String,
    /// The regulation that sets them.
    pub regulation: &'static str,
    /// What the records cannot show, in the authority's words. It names every
    /// requirement for grant that is not one of `requirements`: completed
    /// flight training (CASR 1998 reg 61.475(2)(b)), say. Otherwise a pilot
    /// who meets every one listed is not told of the rest.
    ///
    /// It may also give what is no requirement for grant but a condition of
    /// taking the flight test, and says that it is one: written certification
    /// that the applicant has met the requirements of reg 61.235(2)(a) (reg
    /// 61.235(2)(aa)), say.
    ///
    /// The host shows it wherever it shows the requirements themselves,
    /// whether they are met or not; a summary that leaves it out must not read
    /// as approval. The authority never leaves it blank or a requirement out,
    /// which nothing checks. The name is that of
    /// [`StudentPilotPrivilege::records_cannot_show`](super::StudentPilotPrivilege::records_cannot_show).
    pub records_cannot_show: String,
    /// The requirements that have a result, at least one, each once, in the
    /// authority's order. One that the records cannot show is in
    /// `records_cannot_show`.
    pub requirements: Vec<RequirementForGrant>,
}

impl RequirementsForGrant {
    pub fn new(
        id: RequirementsForGrantId,
        name: impl Into<String>,
        regulation: &'static str,
        records_cannot_show: impl Into<String>,
        requirements: Vec<RequirementForGrant>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            regulation,
            records_cannot_show: records_cannot_show.into(),
            requirements,
        }
    }
}

/// One of a licence's [`RequirementsForGrant`], in the authority's words, and
/// where the pilot stands against it. A requirement that is part of another
/// ("including at least 5 hours of solo flight time", CASR 1998 reg
/// 61.475(2)(d)(ii), say) is one of its own, and its description says so.
///
/// Non-exhaustive, and built with [`RequirementForGrant::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequirementForGrant {
    /// Not the id of any of the authority's
    /// [`requirements`](super::LicensingAuthority::requirements), nor of a
    /// [`StudentPilotRequirement`](super::StudentPilotRequirement).
    pub id: RequirementId,
    /// Its name, in the regulation's words.
    pub name: String,
    /// What meets it, in the authority's words.
    pub description: String,
    /// The regulation that sets it.
    pub regulation: &'static str,
    pub result: RequirementResult,
    /// What the result leaves out, or what the pilot is to do, in the
    /// authority's words. Set with [`with_note`](RequirementForGrant::with_note).
    pub note: Option<String>,
}

impl RequirementForGrant {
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

    /// The requirement, with its [`note`](RequirementForGrant::note). A blank
    /// note is no note: the field is `None`.
    pub fn with_note(self, note: impl Into<String>) -> Self {
        Self {
            note: Some(note.into()).filter(|note| !note.trim().is_empty()),
            ..self
        }
    }
}

/// A requirement that the pilot records as met, with a date, as the authority
/// lists it
/// ([`recordable_requirements`](super::LicensingAuthority::recordable_requirements)):
/// an aeronautical knowledge examination, or general English language
/// proficiency, say. It says what can be recorded, and not that it has been:
/// one recorded is a [`RequirementMet`].
///
/// Never one worked out from the logbook, the medical or the date of birth
/// (hours, age), and never a demonstration of skill (a flight test), which is
/// an [`Assessment`](crate::entry::Assessment) on its flight.
///
/// Non-exhaustive, and built with [`RecordableRequirement::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordableRequirement {
    /// Stable, as a host stores it with the date ([`RequirementMet::id`]). A
    /// row that rests on it has a [`RequirementId`] of its own.
    pub id: TermId,
    /// Its kind, by which a host words a result of it.
    pub kind: RecordableRequirementKind,
    /// Its name, in the authority's words, for display only.
    pub name: String,
    /// The regulation that requires it, or that it is set under.
    pub regulation: &'static str,
}

impl RecordableRequirement {
    pub fn new(
        id: TermId,
        kind: RecordableRequirementKind,
        name: impl Into<String>,
        regulation: &'static str,
    ) -> Self {
        Self {
            id,
            kind,
            name: name.into(),
            regulation,
        }
    }
}

/// The kind of a [`RecordableRequirement`], so that the host can word a result of
/// it without reading an authority's ids: an examination is "passed", and
/// language proficiency requirements are "met", say. The authority gives it as
/// it lists the requirement. It is not stored with a [`RequirementMet`]: the
/// host finds it by the id, among the authority's
/// [`recordable_requirements`](super::LicensingAuthority::recordable_requirements).
/// It is not a [`RequirementKind`](super::RequirementKind), which groups the
/// requirements that currency is worked out for. Decided on
/// [#94](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/94).
///
/// Non-exhaustive, so that a kind an authority needs later is not a breaking
/// change: a host words one it does not know neutrally, as neither passed nor
/// met: "recorded", say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RecordableRequirementKind {
    /// An aeronautical knowledge examination (CASR 1998 reg 61.475(2)(a), say).
    /// Never a medical one.
    Examination,
    /// Proficiency in a language: general English (CASR 1998 reg 61.265), say.
    /// Aviation English (reg 61.255) is of this kind too.
    LanguageProficiency,
}

/// A requirement that the pilot has recorded as met, and the day: one of an
/// authority's [`RecordableRequirement`]s, as recorded with that authority: an
/// examination passed, say. It belongs to no entry. Whether it still
/// counts on a day is not stored: that is the authority's to answer.
///
/// Not every requirement that is met is one of these. Those worked out from the
/// logbook, the medical or the date of birth (hours, age) never are: whether
/// one of them is met is in its [`RequirementResult`] alone. Nor is a
/// demonstration of skill (a flight test), which is an
/// [`Assessment`](crate::entry::Assessment) on its flight.
///
/// This crate does not serialise it, and the stored spelling is the host's. A
/// host stores each as an object with a member for each field,
/// `{"id": "…", "date": "2026-12-01"}`, under `requirements_met`, say, and not
/// as a bare date or a pair, so that a field added later has a place:
/// aviation English language proficiency has a level, which decides how long it
/// is current (CASR 1998 reg 61.260), say.
///
/// Non-exhaustive, and built with [`RequirementMet::new`], so that a
/// field added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequirementMet {
    /// The id of one of the authority's
    /// [`recordable_requirements`](super::LicensingAuthority::recordable_requirements).
    pub id: TermId,
    /// The day the whole requirement was met, which the host tells the pilot
    /// is the day to enter:
    ///
    /// - for an examination, the day it was passed, or the last of its parts
    ///   was;
    /// - for general English language proficiency by an assessment (CASR 1998
    ///   reg 61.265(1)(a)), the day the applicant was assessed as meeting the
    ///   standard;
    /// - for general English language proficiency by a test (reg
    ///   61.265(1)(b)), the day a person mentioned in reg 61.265(2) was
    ///   satisfied, and not the day of the test, which may be years before. A
    ///   test completed with nobody yet satisfied is not recorded.
    pub date: Date,
}

impl RequirementMet {
    pub fn new(id: TermId, date: Date) -> Self {
        Self { id, date }
    }
}
