// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The logbook's common entry: the pilot's claim about a flight or a
//! session, in the terms ICAO's Annex 1 defines, and in the terms the
//! authorities that ask for them share where Annex 1 has none (instructor
//! and examiner time), with the authority-specific information of each
//! authority whose rules the pilot logs it under.

mod aircraft_characteristic;
mod approach;
mod authority_id;
mod authority_specific_information;
mod day_night;
mod instrument_time;
mod logbook;
mod record;
mod route;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use icao_shared_kernel::{Aircraft, AircraftType, Capacity, FlightDuration, FlightRules};
use time::Date;
use uuid::Uuid;

pub use aircraft_characteristic::AircraftCharacteristic;
pub use aircraft_type_descriptions::AircraftDescription;
pub use approach::{Approach, ApproachProcedure};
pub use authority_id::AuthorityId;
pub use authority_specific_information::AuthoritySpecificInformation;
pub use day_night::DayNight;
pub use icao_shared_kernel::{ApproachType, RnpApchMinima};
pub use instrument_time::InstrumentTime;
pub use logbook::{Assessment, AssessmentId, Logbook};
pub use record::Record;
pub use route::Route;

/// Identifies an entry. Opaque: a check only compares and reports it, and
/// the host maps it back to whatever it holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(String);

impl EntryId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What an entry logs: a flight in an aircraft, or a session in a flight
/// simulation training device.
///
/// Equality compares everything it holds, so two entries for one flight can
/// have unequal subjects; to group entries by flight or session, use
/// [`Subject::id`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Flight {
        /// The kernel's `Flight`. One flight can have several entries, one
        /// for each capacity the pilot flew it in.
        flight: Uuid,
        /// Its type designator and registration marks.
        aircraft: Aircraft,
        /// The description of its type, as the host found it; `None` when
        /// it found none.
        description: Option<AircraftDescription>,
        /// Its airframe's characteristics, as recorded for the aircraft.
        characteristics: BTreeSet<AircraftCharacteristic>,
        /// Whether the pilot was "the sole occupant of an aircraft" (Annex 1,
        /// "solo flight time"). Required: a flight has an answer.
        sole_occupant: bool,
    },
    Session {
        /// The kernel's `FstdSession`.
        session: Uuid,
        /// The kernel's `FlightSimulationTrainingDevice`.
        device: Uuid,
        /// The aircraft the device represented, if recorded.
        simulated: Option<Simulated>,
    },
}

/// What a flight simulation training device represented in a session: a type
/// and its configuration, not a registered aircraft. A description and
/// characteristics are of a recorded type only, which is why they sit with
/// it.
///
/// The characteristics belong to the session: a host may pre-fill them (from
/// an aircraft record, or the device's usual configuration), but the session
/// keeps its own copy, so a later change to an aircraft's record does not
/// reclassify a past session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulated {
    /// The type designator of the aircraft represented.
    pub aircraft_type: AircraftType,
    /// The description of that type as the host found it; `None` when it
    /// found none.
    pub description: Option<AircraftDescription>,
    /// The characteristics of the configuration the device represented, as
    /// recorded for the session. They say what the session represented, not
    /// how much of its time counts, which the device's approval answers.
    pub characteristics: BTreeSet<AircraftCharacteristic>,
}

impl Subject {
    /// The id of what the entry logs, by which an authority can group a
    /// pilot's entries: the entries for one flight share an id, as do those
    /// for one session.
    pub fn id(&self) -> SubjectId {
        match self {
            Self::Flight { flight, .. } => SubjectId::Flight(*flight),
            Self::Session { session, .. } => SubjectId::Session(*session),
        }
    }
}

/// The id of a [`Subject`]: the flight or the session an entry logs, which
/// can be hashed and ordered. A flight and a session with the same `Uuid`
/// have different ids.
///
/// The order exists so that the id can go in ordered collections. Every
/// flight comes before every session, and that order is fixed: changing it
/// is a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SubjectId {
    /// The kernel's `Flight`.
    Flight(Uuid),
    /// The kernel's `FstdSession`.
    Session(Uuid),
}

/// Everything an entry is made of, unchecked: build one and pass it to
/// [`Entry::new`]. Each field is described on [`Entry`]'s getter of the same
/// name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryParts {
    pub id: EntryId,
    pub date: Date,
    pub subject: Subject,
    pub route: Option<Route>,
    pub flight_rules: Option<FlightRules>,
    pub flight_time: FlightDuration,
    pub night: FlightDuration,
    pub instructor: FlightDuration,
    pub examiner: FlightDuration,
    pub capacity: Capacity,
    pub pilot_in_command: Option<String>,
    pub flight_crew: Vec<String>,
    pub instrument: InstrumentTime,
    pub approaches: Vec<Approach>,
    pub take_offs: DayNight<u32>,
    pub landings: DayNight<u32>,
    pub authority_information: BTreeMap<AuthorityId, AuthoritySpecificInformation>,
}

/// A logbook entry: the pilot's claim, in ICAO's terms, and each
/// authority's information on it. Built only through [`Entry::new`], so an
/// entry holds its rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    parts: EntryParts,
}

impl Entry {
    /// Check the parts and build the entry, or answer every rule they break.
    pub fn new(parts: EntryParts) -> Result<Self, Vec<EntryError>> {
        let mut errors = Vec::new();
        let blank = |name: &str| name.trim().is_empty();
        if parts.pilot_in_command.as_deref().is_some_and(blank) {
            errors.push(EntryError::EmptyPilotInCommand);
        }
        if parts.flight_crew.iter().any(|name| blank(name)) {
            errors.push(EntryError::EmptyFlightCrewName);
        }
        // Only a name counts as a person: an empty one is refused above.
        if let Subject::Flight {
            sole_occupant: true,
            ..
        } = parts.subject
        {
            if parts
                .pilot_in_command
                .as_deref()
                .is_some_and(|name| !blank(name))
            {
                errors.push(EntryError::SoleOccupantWithPilotInCommand);
            }
            if parts.flight_crew.iter().any(|name| !blank(name)) {
                errors.push(EntryError::SoleOccupantWithFlightCrew);
            }
            // These capacities need another pilot on board. Annex 1: a
            // co-pilot serves in a piloting capacity other than
            // pilot-in-command, and pilot-in-command under supervision is a
            // co-pilot acting under the pilot-in-command's supervision.
            // Dual instruction has the instructor on board (Annex 1; CASR
            // 1998 reg 61.010, dual flight: training "from a pilot
            // instructor occupying a flight control seat"). That a solo
            // entry is refused in these capacities is the owner's decision.
            if matches!(
                parts.capacity,
                Capacity::CoPilot
                    | Capacity::PilotInCommandUnderSupervision
                    | Capacity::DualInstruction
            ) {
                errors.push(EntryError::SoleOccupantInCapacityNeedingAnotherPilot(
                    parts.capacity,
                ));
            }
        }
        if parts.night > parts.flight_time {
            errors.push(EntryError::NightOverFlightTime);
        }
        if parts.instructor > parts.flight_time {
            errors.push(EntryError::InstructorOverFlightTime);
        }
        if parts.examiner > parts.flight_time {
            errors.push(EntryError::ExaminerOverFlightTime);
        }
        let instrument = &parts.instrument;
        // `None`: more than a duration can hold, and so more than the flight
        // time.
        let instrument_time = match parts.subject {
            Subject::Flight { .. } => {
                if instrument.ground.total_minutes() > 0 {
                    errors.push(EntryError::GroundTimeOnFlight);
                }
                instrument.checked_flight()
            }
            Subject::Session { .. } => {
                if instrument.actual.total_minutes() > 0 || instrument.simulated.total_minutes() > 0
                {
                    errors.push(EntryError::InstrumentFlightTimeOnSession);
                }
                Some(instrument.ground)
            }
        };
        if instrument_time.is_none_or(|time| time > parts.flight_time) {
            errors.push(EntryError::InstrumentOverFlightTime);
        }
        if errors.is_empty() {
            Ok(Self { parts })
        } else {
            Err(errors)
        }
    }

    pub fn id(&self) -> &EntryId {
        &self.parts.id
    }

    /// "The date the flight began" (CASR 1998 reg 61.345(3)(a)), as the
    /// pilot's local date.
    pub fn date(&self) -> Date {
        self.parts.date
    }

    pub fn subject(&self) -> &Subject {
        &self.parts.subject
    }

    pub fn route(&self) -> Option<&Route> {
        self.parts.route.as_ref()
    }

    /// The flight rules it was flown under; `None`: not recorded.
    pub fn flight_rules(&self) -> Option<FlightRules> {
        self.parts.flight_rules
    }

    /// Annex 1's "flight time"; for a session, the simulated flight's.
    pub fn flight_time(&self) -> FlightDuration {
        self.parts.flight_time
    }

    /// The part of the flight time flown at night (Annex 1, "night"); the
    /// day part is the rest.
    pub fn night(&self) -> FlightDuration {
        self.parts.night
    }

    /// The time the pilot spent instructing: on a flight, flight time spent
    /// exercising the privileges of a flight instructor rating; on a
    /// session, time spent in the device exercising the privileges of an
    /// instructor rating, a flight instructor's or a simulator
    /// instructor's (CASR 1998 reg 61.345(3)(g) and (4)(d)). The entry's
    /// subject says which. Zero: none.
    ///
    /// Annex 1 defines no instructor time. This is a field common to the
    /// authorities that ask for it, named with the noun they use. What
    /// counts as instructing is the authority's rule, and whether it asks
    /// for the time is its
    /// [`entry_fields`](crate::authority::LicensingAuthority::entry_fields).
    ///
    /// It is not instrument ground time, which is the pilot's own instrument
    /// time in a device, nor simulated instrument time, which is in an
    /// aircraft ([`InstrumentTime`]).
    pub fn instructor(&self) -> FlightDuration {
        self.parts.instructor
    }

    /// The flight time the pilot spent exercising the privileges of a flight
    /// examiner rating (CASR 1998 reg 61.345(3)(h)). Zero: none. On a
    /// session, what it means is the authority's (CASA's reg 61.345(4)
    /// asks for none): the kernel neither refuses nor reads it there.
    ///
    /// Annex 1 defines no examiner time. This is a field common to the
    /// authorities that ask for it, named with the noun they use. What
    /// counts as examining is the authority's rule, and whether it asks for
    /// the time is its
    /// [`entry_fields`](crate::authority::LicensingAuthority::entry_fields).
    pub fn examiner(&self) -> FlightDuration {
        self.parts.examiner
    }

    /// The capacity the pilot claims, in ICAO's terms as the logging
    /// authority defines them.
    pub fn capacity(&self) -> Capacity {
        self.parts.capacity
    }

    /// Who else was the pilot-in-command, by name (for dual instruction, or
    /// a co-pilot's flight); `None` when not recorded, on a session too.
    pub fn pilot_in_command(&self) -> Option<&str> {
        self.parts.pilot_in_command.as_deref()
    }

    /// The other members of the flight crew, by name.
    pub fn flight_crew(&self) -> &[String] {
        &self.parts.flight_crew
    }

    pub fn instrument(&self) -> &InstrumentTime {
        &self.parts.instrument
    }

    /// The instrument approaches the pilot conducted, as recorded.
    pub fn approaches(&self) -> &[Approach] {
        &self.parts.approaches
    }

    pub fn take_offs(&self) -> DayNight<u32> {
        self.parts.take_offs
    }

    pub fn landings(&self) -> DayNight<u32> {
        self.parts.landings
    }

    /// Each authority's information on the entry, keyed by the authority.
    pub fn authority_information(&self) -> &BTreeMap<AuthorityId, AuthoritySpecificInformation> {
        &self.parts.authority_information
    }
}

/// A rule an entry's parts break. Its `Display` is plain English, for logs.
/// Non-exhaustive: a rule added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryError {
    /// A pilot-in-command is named, but the name is empty or only
    /// whitespace.
    EmptyPilotInCommand,
    /// A member of the flight crew is named, but the name is empty or only
    /// whitespace.
    EmptyFlightCrewName,
    /// The pilot was the sole occupant, but a pilot-in-command is named.
    SoleOccupantWithPilotInCommand,
    /// The pilot was the sole occupant, but flight crew are named.
    SoleOccupantWithFlightCrew,
    /// The pilot was the sole occupant, but the capacity (co-pilot,
    /// pilot-in-command under supervision, or dual instruction) needs
    /// another pilot on board.
    SoleOccupantInCapacityNeedingAnotherPilot(Capacity),
    /// More night than flight time.
    NightOverFlightTime,
    /// More instructor time than flight time.
    InstructorOverFlightTime,
    /// More examiner time than flight time.
    ExaminerOverFlightTime,
    /// More instrument time than flight time: instrument flight time on a
    /// flight, instrument ground time on a session.
    InstrumentOverFlightTime,
    /// Instrument ground time on a flight, which is in an aircraft.
    GroundTimeOnFlight,
    /// Instrument flight time, actual or simulated, on a session, which is
    /// on the ground.
    InstrumentFlightTimeOnSession,
}

impl fmt::Display for EntryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPilotInCommand => f.write_str("the pilot-in-command's name is empty"),
            Self::EmptyFlightCrewName => f.write_str("a flight crew member's name is empty"),
            Self::SoleOccupantWithPilotInCommand => {
                f.write_str("a sole occupant's entry names a pilot-in-command")
            }
            Self::SoleOccupantWithFlightCrew => {
                f.write_str("a sole occupant's entry names flight crew")
            }
            Self::SoleOccupantInCapacityNeedingAnotherPilot(capacity) => {
                let capacity = match capacity {
                    Capacity::CoPilot => "co-pilot",
                    Capacity::PilotInCommandUnderSupervision => {
                        "pilot-in-command under supervision"
                    }
                    Capacity::DualInstruction => "dual instruction",
                    _ => "a capacity that",
                };
                write!(
                    f,
                    "a sole occupant cannot log {capacity}: it needs another pilot on board"
                )
            }
            Self::NightOverFlightTime => f.write_str("the night time is more than the flight time"),
            Self::InstructorOverFlightTime => {
                f.write_str("the instructor time is more than the flight time")
            }
            Self::ExaminerOverFlightTime => {
                f.write_str("the examiner time is more than the flight time")
            }
            Self::InstrumentOverFlightTime => {
                f.write_str("the instrument time is more than the flight time")
            }
            Self::GroundTimeOnFlight => f.write_str("a flight has instrument ground time"),
            Self::InstrumentFlightTimeOnSession => {
                f.write_str("a session has instrument flight time")
            }
        }
    }
}

impl std::error::Error for EntryError {}
