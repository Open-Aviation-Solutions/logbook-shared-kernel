// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An instrument approach the pilot conducted.

use icao_shared_kernel::{ApproachType, LocationIndicator};

use super::AuthorityId;
use crate::authority::TermId;

/// The type of instrument approach procedure flown (CASR reg 61.345(3)(k)):
/// one of ICAO's, or one an authority declares in its
/// [`approach_types`](crate::authority::LicensingAuthority::approach_types),
/// as decided on logbook-shared-kernel#81.
///
/// No ICAO type stands behind an authority's, so only ICAO's has a 2D or 3D
/// class ([`ApproachType::is_3d`]); the authority's own checks read one of
/// its own types by matching both `authority` to its id and `id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ApproachProcedure {
    /// One of ICAO's.
    Icao(ApproachType),
    /// One the authority `authority` declares, by its term's id. An entry is
    /// shared by all of the pilot's authorities, and a term id is opaque
    /// within its own authority, so the authority is named with it.
    ///
    /// Nothing here checks that `id` is one of that authority's
    /// [`approach_types`](crate::authority::LicensingAuthority::approach_types),
    /// which the kernel cannot do without the authorities: the host keeps it
    /// among them.
    Authority { authority: AuthorityId, id: TermId },
}

impl From<ApproachType> for ApproachProcedure {
    fn from(approach_type: ApproachType) -> Self {
        Self::Icao(approach_type)
    }
}

/// An instrument approach the pilot conducted, and where, and whether it
/// ended in a circling manoeuvre.
///
/// `procedure` is the procedure flown; for one of ICAO's,
/// [`ApproachType::is_3d`] gives whether it was a 2D or a 3D operation
/// (Annex 6). `circled` is whether it was extended by a circling approach,
/// which does not change that class: Annex 6 Part I names a "circling
/// approach operation" beside a 2D one, in its definition of minimum descent
/// altitude or height, and does not class a circled approach as 2D. An
/// authority reads `circled()` for its own rules on circling approaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approach {
    procedure: ApproachProcedure,
    aerodrome: Option<LocationIndicator>,
    circled: bool,
}

impl Approach {
    /// An approach at `aerodrome`, given by its ICAO location indicator
    /// (Doc 7910), or at none recorded: a record brought up to date from a
    /// count that named no aerodrome has none, so none is allowed for good
    /// (pilot-logbook#325). `circled` is whether the approach ended in a
    /// circling manoeuvre.
    pub fn new(
        procedure: impl Into<ApproachProcedure>,
        aerodrome: Option<LocationIndicator>,
        circled: bool,
    ) -> Self {
        Self {
            procedure: procedure.into(),
            aerodrome,
            circled,
        }
    }

    pub fn procedure(&self) -> &ApproachProcedure {
        &self.procedure
    }

    /// The aerodrome, if one is recorded.
    pub fn aerodrome(&self) -> Option<&LocationIndicator> {
        self.aerodrome.as_ref()
    }

    /// Whether the approach ended in a circling manoeuvre.
    pub fn circled(&self) -> bool {
        self.circled
    }
}
