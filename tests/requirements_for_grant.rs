// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A licence's requirements for grant, over a made-up authority whose rules
//! are no State's. Like CASR 1998 reg 61.475, with numbers of its own, it has
//! requirements that the records show and one, completed training, that they
//! cannot.

use std::collections::BTreeSet;

use icao_shared_kernel::{Capacity, FlightDuration, MinimumAges};
use logbook_shared_kernel::authority::window::add_months_clamped;
use logbook_shared_kernel::{
    AircraftCharacteristic, AircraftDescription, AuthorityId, AuthoritySpecificInformation,
    AuthorityTotal, Classification, CurrencyResult, DateRange, Entry, EventWindow, Expiry,
    HeldMedical, LicenceTitleTerm, LicensingAuthority, Logbook, PilotDetail, Privilege,
    PrivilegeId, Problem, Questions, Record, RecordableRequirement, RecordableRequirementKind,
    Requirement, RequirementForGrant, RequirementId, RequirementMet, RequirementResult,
    RequirementsForGrant, RequirementsForGrantId, Subject, Term, TermId,
};
use serde_json::{json, Value};
use time::macros::date;
use time::{Date, Duration};

mod common;
use common::{assessment, flight_parts, session_parts};

const TODAY: Date = date!(2026 - 12 - 23);
const NOT_SHOWN: &str = "You must also have completed the training (rule 7). \
                         Before the test, the school must certify that you may take it (rule 8).";
const ALL: [&str; 7] = [
    "age",
    "flight-time",
    "dual",
    "solo",
    "examination",
    "language",
    "test",
];

/// The licence needs an age of 18, 4 hours of flight time, including 2 dual
/// and 1 solo, an examination passed in the past 2 years, language proficiency
/// assessed on any day, and a flight test. It also needs completed training, which has no row, so the text for what the
/// records cannot show names it, apart from a condition of taking the test. A
/// pilot who holds the licence is not told what it requires.
struct MadeUp(AuthorityId);

impl MadeUp {
    fn test(&self, logbook: &Logbook, as_of: Date) -> RequirementResult {
        let answers = info(json!({"kind": "test"}));
        let mut window = EventWindow::new(as_of, 0, 1);
        let of_kind = logbook.assessments.iter().filter(|a| {
            let information = a.authority_information.get(&self.0);
            a.date <= as_of
                && information
                    .is_some_and(|i| i.holds_answers(&answers) && i.value()["passed"] == true)
        });
        of_kind.for_each(|passed| window.record_assessment(passed));
        let mut result = window.result();
        result.expiry = result.expiry.map(|_| Expiry::Never);
        RequirementResult::Assessment {
            result,
            by_type: Vec::new(),
            answers,
        }
    }
}

impl LicensingAuthority for MadeUp {
    fn recordable_requirements(&self) -> Vec<RecordableRequirement> {
        vec![
            RecordableRequirement::new(
                TermId::new("licence-examination"),
                RecordableRequirementKind::Examination,
                "Knowledge examination",
                "rule 5",
            ),
            RecordableRequirement::new(
                TermId::new("general-language"),
                RecordableRequirementKind::LanguageProficiency,
                "General language proficiency",
                "rule 9",
            ),
        ]
    }

    fn requirements_for_grant(
        &self,
        held: &BTreeSet<TermId>,
        _: Option<&str>,
        date_of_birth: Option<Date>,
        _: &[HeldMedical],
        requirements_met: &[RequirementMet],
        logbook: &Logbook,
        as_of: Date,
    ) -> Vec<RequirementsForGrant> {
        if held.contains(&TermId::new("licence")) {
            return Vec::new();
        }
        // Flights only: a session has no flight time.
        let hours = |required: i64, counts: fn(Capacity, bool) -> bool| {
            let counted = logbook.entries.iter().filter(|e| match e.subject() {
                Subject::Flight { sole_occupant, .. } => {
                    e.date() <= as_of && counts(e.capacity(), *sole_occupant)
                }
                Subject::Session { .. } => false,
            });
            RequirementResult::FlightTime {
                completed: minutes(counted.map(|e| e.flight_time().total_minutes()).sum()),
                required: minutes(required * 60),
            }
        };
        // The latest that counts, from `counted_from` if it lapses.
        let recordable = |id: &str, counted_from: Option<Date>| {
            let id = TermId::new(id);
            let date = requirements_met
                .iter()
                .filter(|met| met.id == id && met.date <= as_of)
                .map(|met| met.date)
                .filter(|day| counted_from.is_none_or(|from| *day >= from))
                .max();
            RequirementResult::recordable(id, date)
        };
        let of_age = date_of_birth
            .and_then(|born| add_months_clamped(born, 18 * 12))
            .is_some_and(|birthday| birthday <= as_of);
        let row = |id: &str, regulation, result| {
            RequirementForGrant::new(
                RequirementId::new(id),
                id,
                "what meets it",
                regulation,
                result,
            )
        };
        vec![RequirementsForGrant::new(
            RequirementsForGrantId::new("licence-aeroplane"),
            "Licence (aeroplane)",
            "rule 1",
            NOT_SHOWN,
            vec![
                row(
                    "age",
                    "rule 2",
                    RequirementResult::Pilot {
                        detail: PilotDetail::DateOfBirth,
                        met: of_age,
                    },
                ),
                row("flight-time", "rule 3", hours(4, |_, _| true)),
                row(
                    "dual",
                    "rule 3",
                    hours(2, |capacity, _| capacity == Capacity::DualInstruction),
                ),
                row("solo", "rule 4", hours(1, |_, solo| solo)),
                row(
                    "examination",
                    "rule 5",
                    recordable("licence-examination", add_months_clamped(as_of, -24)),
                )
                .with_note("A pass counts for 2 years."),
                row("language", "rule 9", recordable("general-language", None)),
                row("test", "rule 6", self.test(logbook, as_of)),
            ],
        )]
    }

    fn id(&self) -> &AuthorityId {
        &self.0
    }
    fn counts(&self, _: &Entry) -> bool {
        true
    }
    fn classify(
        &self,
        _: &AircraftDescription,
        _: &BTreeSet<AircraftCharacteristic>,
    ) -> Option<Classification> {
        None
    }
    fn licence_titles(&self) -> Vec<LicenceTitleTerm> {
        Vec::new()
    }
    fn ratings_and_endorsements(&self) -> Vec<Term> {
        Vec::new()
    }
    fn minimum_ages(&self) -> MinimumAges {
        MinimumAges::default()
    }
    fn medical_in_force(&self, _: &HeldMedical, _: &PrivilegeId, _: Date, _: Date) -> bool {
        false
    }
    fn medical_last_day_in_force(
        &self,
        _: &HeldMedical,
        _: &PrivilegeId,
        _: Date,
        _: Date,
    ) -> Option<Expiry> {
        None
    }
    fn requirements(&self) -> Vec<Requirement> {
        Vec::new()
    }
    fn requirements_for(&self, _: &BTreeSet<TermId>) -> Vec<Requirement> {
        Vec::new()
    }
    fn privileges_for(&self, _: &BTreeSet<TermId>) -> Vec<Privilege> {
        Vec::new()
    }
    fn currency(&self, _: Date, _: &Logbook) -> Vec<(RequirementId, CurrencyResult)> {
        Vec::new()
    }
    fn totals(&self, _: &Logbook, _: DateRange) -> Vec<AuthorityTotal> {
        Vec::new()
    }
    fn questions_for(&self, _: Record) -> Questions {
        Questions::new(1, Vec::new()).unwrap()
    }
    fn problems_for(&self, _: Record, _: &AuthoritySpecificInformation) -> Vec<Problem> {
        Vec::new()
    }
}

fn id() -> AuthorityId {
    AuthorityId::new("XX", "TEST").unwrap()
}

fn info(value: Value) -> AuthoritySpecificInformation {
    AuthoritySpecificInformation::new(value)
}

fn minutes(total: i64) -> FlightDuration {
    FlightDuration::new(total).unwrap()
}

/// An applicant's records.
#[derive(Default)]
struct Applicant {
    held: BTreeSet<TermId>,
    born: Option<Date>,
    requirements_met: Vec<RequirementMet>,
    logbook: Logbook,
}

impl Applicant {
    /// A flight yesterday of `total` minutes, solo or dual, and an assessment
    /// on it unless `assessed` is null.
    fn fly(&mut self, total: i64, solo: bool, assessed: Value) {
        let name = format!("e{}", self.logbook.entries.len());
        let capacity = if solo {
            Capacity::PilotInCommand
        } else {
            Capacity::DualInstruction
        };
        let mut parts = flight_parts(&name, capacity);
        parts.date = TODAY - Duration::days(1);
        parts.flight_time = minutes(total);
        if let Subject::Flight { sole_occupant, .. } = &mut parts.subject {
            *sole_occupant = solo;
        }
        let entry = Entry::new(parts).unwrap();
        if !assessed.is_null() {
            let mut a = assessment(&name, &entry);
            a.authority_information.insert(id(), info(assessed));
            self.logbook.assessments.push(a);
        }
        self.logbook.entries.push(entry);
    }

    fn record_met(&mut self, id: &str, on: Date) {
        let recorded = RequirementMet::new(TermId::new(id), on);
        self.requirements_met.push(recorded);
    }

    /// Asked as a host asks, through the trait object.
    fn answered(&self) -> Vec<RequirementsForGrant> {
        let authority: Box<dyn LicensingAuthority> = Box::new(MadeUp(id()));
        authority.requirements_for_grant(
            &self.held,
            None,
            self.born,
            &[],
            &self.requirements_met,
            &self.logbook,
            TODAY,
        )
    }

    /// The one licence's requirements that a pilot who does not hold it is
    /// given.
    fn asked(&self) -> RequirementsForGrant {
        let mut answered = self.answered();
        assert_eq!(answered.len(), 1);
        answered.remove(0)
    }

    fn result(&self, id: &str) -> RequirementResult {
        let rows = self.asked().requirements;
        let row = rows.into_iter().find(|r| r.id.as_str() == id);
        row.unwrap().result
    }

    fn met(&self) -> Vec<String> {
        let rows = self.asked().requirements.into_iter();
        rows.filter(|r| r.result.is_met())
            .map(|r| r.id.as_str().to_owned())
            .collect()
    }
}

#[test]
fn a_new_applicant_is_given_every_row_in_order_and_meets_none() {
    let applicant = Applicant::default();
    let asked = applicant.asked();
    let ids: Vec<_> = asked.requirements.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ALL);
    assert!(applicant.met().is_empty());
    assert_eq!(asked.id.as_str(), "licence-aeroplane");
    assert_eq!(asked.name, "Licence (aeroplane)");
    assert_eq!(asked.regulation, "rule 1");
    assert_eq!(asked.records_cannot_show, NOT_SHOWN);
}

#[test]
fn a_licence_already_held_is_left_out_and_another_thing_held_leaves_nothing_out() {
    let mut pilot = Applicant::default();
    pilot.held.insert(TermId::new("a-rating"));
    assert_eq!(pilot.asked().name, "Licence (aeroplane)");
    pilot.held.insert(TermId::new("licence"));
    assert!(pilot.answered().is_empty());
}

#[test]
fn an_applicant_who_meets_every_row_is_still_told_what_the_records_cannot_show() {
    let mut applicant = Applicant {
        born: Some(date!(2008 - 12 - 23)), // 18 today
        ..Applicant::default()
    };
    applicant.record_met("licence-examination", TODAY);
    applicant.record_met("general-language", TODAY);
    applicant.fly(180, false, json!({"kind": "test", "passed": true}));
    applicant.fly(60, true, Value::Null);
    assert_eq!(applicant.met(), ALL);
    assert_eq!(applicant.asked().records_cannot_show, NOT_SHOWN);

    applicant.born = Some(date!(2008 - 12 - 24));
    assert_eq!(applicant.met(), ALL[1..]);
}

#[test]
fn flight_time_is_met_once_exactly_what_is_required_is_completed() {
    let mut applicant = Applicant::default();
    let time = |completed, required| RequirementResult::FlightTime {
        completed: minutes(completed),
        required: minutes(required),
    };
    applicant.fly(119, false, Value::Null);
    applicant.fly(59, true, Value::Null);
    assert_eq!(applicant.result("flight-time"), time(178, 240));
    assert_eq!(applicant.result("dual"), time(119, 120));
    assert_eq!(applicant.result("solo"), time(59, 60));
    assert!(applicant.met().is_empty());

    applicant.fly(1, false, Value::Null);
    assert_eq!(applicant.met(), ["dual"]);
    applicant.fly(1, true, Value::Null);
    assert_eq!(applicant.met(), ["dual", "solo"]);
    applicant.fly(60, true, Value::Null);
    assert_eq!(applicant.met(), ["flight-time", "dual", "solo"]);
    assert_eq!(applicant.result("solo"), time(120, 60)); // more than required
}

#[test]
fn a_session_in_a_device_is_not_flight_time() {
    let mut applicant = Applicant::default();
    let mut parts = session_parts("s", Capacity::DualInstruction);
    parts.date = TODAY;
    applicant.logbook.entries.push(Entry::new(parts).unwrap());
    let RequirementResult::FlightTime { completed, .. } = applicant.result("flight-time") else {
        panic!("not flight time")
    };
    assert_eq!(completed, minutes(0));
}

#[test]
fn a_recordable_result_names_a_requirement_the_authority_lists() {
    let listed = MadeUp(id()).recordable_requirements();
    let listed: Vec<_> = listed.into_iter().map(|r| r.id).collect();
    let rows = Applicant::default().asked().requirements.into_iter();
    let named: Vec<_> = rows
        .filter_map(|row| match row.result {
            RequirementResult::Recordable { id, date, .. } => {
                assert_eq!(date, None);
                Some(id)
            }
            _ => None,
        })
        .collect();
    assert_eq!(named, listed);
}

#[test]
fn a_host_words_a_recordable_result_by_the_kind_of_the_requirement_it_names() {
    let mut applicant = Applicant::default();
    applicant.record_met("licence-examination", TODAY);
    applicant.record_met("general-language", TODAY);
    let listed = MadeUp(id()).recordable_requirements();
    let worded = |row: &str| {
        let RequirementResult::Recordable { id, .. } = applicant.result(row) else {
            panic!("not recordable")
        };
        let requirement = listed.iter().find(|r| r.id == id).unwrap();
        match requirement.kind {
            RecordableRequirementKind::Examination => "passed",
            RecordableRequirementKind::LanguageProficiency => "met",
            _ => "recorded", // a kind this host does not know
        }
    };
    assert_eq!(worded("examination"), "passed");
    assert_eq!(worded("language"), "met");
}

#[test]
fn a_requirement_met_that_lapses_is_met_only_while_the_authority_counts_it() {
    let mut applicant = Applicant::default();
    let result = |date| RequirementResult::recordable(TermId::new("licence-examination"), date);
    assert_eq!(applicant.result("examination"), result(None));

    applicant.record_met("another-examination", TODAY);
    applicant.record_met("licence-examination", TODAY + Duration::days(1));
    applicant.record_met("licence-examination", date!(2024 - 12 - 22)); // too old to count
    assert_eq!(applicant.result("examination"), result(None));
    assert!(applicant.met().is_empty());

    applicant.record_met("licence-examination", date!(2024 - 12 - 23));
    let passed = result(Some(date!(2024 - 12 - 23)));
    assert_eq!(applicant.result("examination"), passed);
    assert_eq!(applicant.met(), ["examination"]);
}

#[test]
fn a_requirement_met_that_is_no_examination_counts_from_the_day_it_is_dated() {
    let mut applicant = Applicant::default();
    let result = |date| RequirementResult::recordable(TermId::new("general-language"), date);
    applicant.record_met("general-language", TODAY + Duration::days(1));
    assert_eq!(applicant.result("language"), result(None));
    assert!(applicant.met().is_empty());

    applicant.record_met("general-language", date!(2010 - 01 - 31)); // it never lapses
    let assessed = result(Some(date!(2010 - 01 - 31)));
    assert_eq!(applicant.result("language"), assessed);
    assert_eq!(applicant.met(), ["language"]);
}

#[test]
fn a_flight_test_is_met_when_passed_and_not_when_failed() {
    let mut applicant = Applicant::default();
    applicant.fly(30, false, json!({"kind": "test", "passed": false}));
    assert!(!applicant.result("test").is_met());
    applicant.fly(30, false, json!({"kind": "test", "passed": true}));
    assert!(applicant.result("test").is_met());
}

#[test]
fn a_note_is_kept_and_a_blank_one_is_none() {
    let row = Applicant::default().asked().requirements.remove(4);
    assert_eq!(row.note.as_deref(), Some("A pass counts for 2 years."));
    assert_eq!(row.with_note(" \t").note, None);
}
