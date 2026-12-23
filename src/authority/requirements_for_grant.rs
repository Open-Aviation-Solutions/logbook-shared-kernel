// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a licence requires before it is granted, and how far the pilot has
//! got, as an authority answers it
//! ([`requirements_for_grant`](super::LicensingAuthority::requirements_for_grant)),
//! and the examinations that some of those requirements rest on.
//!
//! "Requirements for grant" is Part 61's heading (CASR 1998 regs 61.475 and
//! 61.515, say), as decided on
//! [logbook-shared-kernel#94](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/94).
//! Annex 1's is "requirements for the issue of the licence" (2.3.1, say).
//!
//! An "examination" here is an aeronautical knowledge examination (CASR 1998
//! reg 61.010), never a medical one
//! ([`MedicalDate::Examination`](super::MedicalDate::Examination)). Annex 1
//! names none: it asks an applicant to have "demonstrated a level of
//! knowledge" (2.3.1.2).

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
/// or that the pilot may take the flight test: the host shows
/// [`records_cannot_show`](RequirementsForGrant::records_cannot_show) too.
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
    /// The host always shows it, whether the requirements are met or not. The
    /// authority never leaves it blank or a requirement out, which nothing
    /// checks. The name is that of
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

/// An aeronautical knowledge examination the authority's rules name, in its
/// words ([`examinations`](super::LicensingAuthority::examinations)).
///
/// Non-exhaustive, and built with [`ExaminationTerm::new`], so that a field
/// added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExaminationTerm {
    /// Stable, as a host stores it with a pass
    /// ([`PassedExamination::id`]).
    pub id: TermId,
    /// Its name, in the authority's words, for display only.
    pub name: String,
    /// The regulation that requires it to be passed, or that it is set under.
    pub regulation: &'static str,
}

impl ExaminationTerm {
    pub fn new(id: TermId, name: impl Into<String>, regulation: &'static str) -> Self {
        Self {
            id,
            name: name.into(),
            regulation,
        }
    }
}

/// An aeronautical knowledge examination a pilot has passed, as recorded with
/// one authority. It belongs to no entry, so it is no
/// [`Assessment`](crate::entry::Assessment). Whether it still counts on a day
/// is not stored: that is the authority's to answer.
///
/// Non-exhaustive, and built with [`PassedExamination::new`], so that a field
/// added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PassedExamination {
    /// The id of one of the authority's
    /// [`examinations`](super::LicensingAuthority::examinations).
    pub id: TermId,
    /// The day it was passed: for one taken in parts, the day the last part
    /// was.
    pub date_passed: Date,
}

impl PassedExamination {
    pub fn new(id: TermId, date_passed: Date) -> Self {
        Self { id, date_passed }
    }
}
