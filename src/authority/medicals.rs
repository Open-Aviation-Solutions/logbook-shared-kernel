// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The medicals an authority accepts, and a medical a pilot holds.
//!
//! "Medical" is the kernel's own word, for every kind of evidence of medical
//! fitness an authority accepts: certificates, declarations, exemptions and
//! the FAA's BasicMed alike, which no regulatory term covers together
//! (decided on logbook-shared-kernel#67). Each kind keeps its authority's
//! title in its [`Term`]: "class 2 medical certificate" or "Basic Class 2",
//! say. Annex 1's Medical Assessment is icao-shared-kernel's
//! [`MedicalAssessmentClass`], which an authority's kind may be issued as.

use std::collections::BTreeMap;

use icao_shared_kernel::MedicalAssessmentClass;
use time::Date;

use super::{Term, TermId};
use crate::entry::AuthorityId;

/// One kind of medical an authority issues or accepts: an Annex 1 class of
/// Medical Assessment under the authority's own term for it, or one of its
/// own, which Annex 1 has no class for. Identified by its term's id, which is
/// opaque: a host matches on it and never on a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MedicalTerm {
    /// An Annex 1 class, with the authority's term for it: "class 2 medical
    /// certificate", say.
    Annex1 {
        class: MedicalAssessmentClass,
        term: Term,
        /// The dates its document gives, which the host asks for.
        dates: Vec<MedicalDate>,
    },
    /// One of the authority's own, which Annex 1 has no class for: CASA's
    /// Basic Class 2, or the FAA's BasicMed, say.
    National {
        term: Term,
        /// The dates its document gives, which the host asks for.
        dates: Vec<MedicalDate>,
        /// The limits it puts on a flight, in the authority's words, for a
        /// medical that allows a privilege only within them (passengers, take-off
        /// weight, day VFR, say). The host shows them and does not evaluate
        /// them. `None`: it puts no limits on a flight.
        limits: Option<String>,
    },
}

impl MedicalTerm {
    /// The authority's term for the medical, whichever kind it is. Its id is
    /// what a [`HeldMedical`] and a privilege's
    /// [`medicals`](super::Privilege::medicals) name it by.
    pub fn term(&self) -> &Term {
        match self {
            Self::Annex1 { term, .. } | Self::National { term, .. } => term,
        }
    }

    /// The dates its document gives, whichever kind it is.
    pub fn dates(&self) -> &[MedicalDate] {
        match self {
            Self::Annex1 { dates, .. } | Self::National { dates, .. } => dates,
        }
    }

    /// The limits it puts on a flight; `None` for an Annex 1 class, and for an
    /// own kind with none.
    pub fn limits(&self) -> Option<&str> {
        match self {
            Self::Annex1 { .. } => None,
            Self::National { limits, .. } => limits.as_deref(),
        }
    }
}

/// A date a medical's document gives. Which ones it gives is its kind's
/// ([`MedicalTerm::dates`]): an expiry for one, the date of the examination
/// for another, from which the authority works out how long it is in force.
///
/// Non-exhaustive, so that a date a kind needs later is not a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum MedicalDate {
    /// The date it expires.
    Expiry,
    /// The date of the medical examination.
    Examination,
    /// The date it was issued.
    Issue,
    /// The date it was signed.
    Signing,
    /// The date it was declared.
    Declaration,
    /// Its renewal date (logbook-shared-kernel#97). Whether the medical is in
    /// force on that day is the authority's rule: CASA's record of class 5
    /// medical self-declaration serves only an operation conducted before that
    /// date (CASA EX01/24, s 25(1)(c)), say.
    Renewal,
}

/// A medical a pilot holds: the authority that issued it, its kind, the dates
/// its document gives and the conditions written on it.
///
/// It belongs to an authority, not a licence, as a held licence names its
/// authority: one medical serves every licence the pilot holds from that
/// authority. Whether it is in force, for a privilege on a day, is not stored:
/// it is the authority's
/// [`medical_in_force`](super::LicensingAuthority::medical_in_force), and
/// through which day its
/// [`medical_last_day_in_force`](super::LicensingAuthority::medical_last_day_in_force).
/// An extension is recorded as the new date, not worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldMedical {
    /// The authority that issued it.
    pub authority: AuthorityId,
    /// Its kind: the id of one of that authority's
    /// [`medicals`](super::LicensingAuthority::medicals).
    pub medical: TermId,
    /// The dates its document gives, each once: those of its kind's
    /// [`MedicalTerm::dates`]. Nothing checks it; a date missing makes it not
    /// in force ([`medical_in_force`](super::LicensingAuthority::medical_in_force)).
    pub dates: BTreeMap<MedicalDate, Date>,
    /// The conditions written on it, as written. The host shows them; nothing
    /// evaluates them yet.
    pub conditions: Vec<String>,
}

impl HeldMedical {
    pub fn new(
        authority: AuthorityId,
        medical: TermId,
        dates: BTreeMap<MedicalDate, Date>,
        conditions: Vec<String>,
    ) -> Self {
        Self {
            authority,
            medical,
            dates,
            conditions,
        }
    }

    /// The date of `which` its document gives, if it gives one.
    pub fn date(&self, which: MedicalDate) -> Option<Date> {
        self.dates.get(&which).copied()
    }
}
