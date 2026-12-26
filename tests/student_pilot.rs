// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a student pilot may do, over a made-up authority whose rules are no
//! State's: it answers each kind of requirement in pilot-logbook#551's table,
//! with numbers of its own.

use std::collections::{BTreeMap, BTreeSet};

use icao_shared_kernel::{Aircraft, AircraftType, Capacity, FlightDuration, MinimumAges};
use logbook_shared_kernel::authority::window::add_months_clamped;
use logbook_shared_kernel::{
    AircraftCharacteristic, AircraftDescription, Assessment, AuthorityId,
    AuthoritySpecificInformation, AuthorityTotal, Classification, CurrencyResult, DateRange, Entry,
    EventWindow, Expiry, HeldMedical, LicenceTitleTerm, LicensingAuthority, Logbook, MedicalDate,
    PilotDetail, Privilege, PrivilegeId, PrivilegePart, Problem, Questions, Record, Requirement,
    RequirementId, RequirementResult, SoloFlightTimeLimit, StudentPilotPrivilege,
    StudentPilotRequirement, Subject, Term, TermId,
};
use serde_json::{json, Value};
use time::macros::date;
use time::{Date, Duration};

mod common;
use common::{assessment, c172, flight_parts, session_parts};

const TODAY: Date = date!(2026 - 12 - 21);
const APPROVAL: &str = "An instructor must approve each flight.";

/// Solo flight needs a number, an age of 16, a medical, a check passed in the
/// type in the past 20 days, less than 2 hours solo since the last check
/// passed, and, for each part, the school's assessment.
struct MadeUp(AuthorityId);

impl MadeUp {
    /// The assessments that hold `answers` and were passed by `as_of`.
    fn passed<'a>(
        &'a self,
        logbook: &'a Logbook,
        answers: &'a AuthoritySpecificInformation,
        as_of: Date,
    ) -> impl Iterator<Item = &'a Assessment> {
        logbook.assessments.iter().filter(move |a| {
            a.date <= as_of
                && a.authority_information
                    .get(&self.0)
                    .is_some_and(|i| i.holds_answers(answers) && i.value()["passed"] == true)
        })
    }

    /// The check, which counts only for the type it was in: one whose type
    /// can't be listed does not count.
    fn check(&self, logbook: &Logbook, as_of: Date) -> RequirementResult {
        let answers = info(json!({"kind": "check"}));
        let mut listable = EventWindow::new(as_of, 20, 1);
        let mut windows: Vec<(AircraftType, EventWindow)> = Vec::new();
        for passed in self.passed(logbook, &answers, as_of) {
            let entry = logbook.entries.iter().find(|e| *e.id() == passed.entry);
            let Some(Subject::Flight { aircraft, .. }) = entry.map(Entry::subject) else {
                continue;
            };
            let flown = &aircraft.aircraft_type;
            if flown.as_str() == "ZZZZ" {
                continue;
            }
            listable.record_assessment(passed);
            let at = windows.iter().position(|(t, _)| t == flown);
            let at = at.unwrap_or_else(|| {
                windows.push((flown.clone(), EventWindow::new(as_of, 20, 1)));
                windows.len() - 1
            });
            windows[at].1.record_assessment(passed);
        }
        RequirementResult::Assessment {
            result: listable.result(),
            by_type: windows
                .into_iter()
                .map(|(flown, window)| (flown, window.result()))
                .filter(|(_, result)| result.is_current())
                .collect(),
            answers,
        }
    }

    fn solo_time(&self, logbook: &Logbook, as_of: Date) -> SoloFlightTimeLimit {
        let answers = info(json!({"kind": "check"}));
        let since = self.passed(logbook, &answers, as_of).map(|a| a.date).max();
        let solo = logbook.entries.iter().filter(|e| {
            matches!(
                e.subject(),
                Subject::Flight {
                    sole_occupant: true,
                    ..
                }
            ) && since.is_some_and(|since| (since..=as_of).contains(&e.date()))
        });
        SoloFlightTimeLimit {
            since,
            used: minutes(solo.map(|e| e.flight_time().total_minutes()).sum()),
            limit: minutes(120),
        }
    }

    /// The school's assessment for `kind` of flight, which never expires.
    fn school(&self, logbook: &Logbook, kind: &str, as_of: Date) -> RequirementResult {
        let answers = info(json!({"kind": "school", "flight": kind}));
        let mut window = EventWindow::new(as_of, 0, 1);
        self.passed(logbook, &answers, as_of)
            .for_each(|passed| window.record_assessment(passed));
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
    fn student_pilot_privileges(
        &self,
        reference_number: Option<&str>,
        date_of_birth: Option<Date>,
        medicals: &[HeldMedical],
        logbook: &Logbook,
        as_of: Date,
    ) -> Vec<StudentPilotPrivilege> {
        let solo = PrivilegeId::new("student-solo");
        let requirement = |id: &str, regulation, result| {
            StudentPilotRequirement::new(
                RequirementId::new(id),
                id,
                "what meets it",
                regulation,
                result,
            )
        };
        let pilot = |detail, met| RequirementResult::Pilot { detail, met };
        let of_age = date_of_birth
            .and_then(|born| add_months_clamped(born, 16 * 12))
            .is_some_and(|birthday| birthday <= as_of);
        let fit = date_of_birth.is_some_and(|born| {
            medicals
                .iter()
                .any(|held| self.medical_in_force(held, &solo, as_of, born))
        });
        let part = |name: &str| {
            let ids = ["number", "age", "medical", "check", "solo-time", name];
            PrivilegePart::new(name, ids.map(RequirementId::new).to_vec())
        };
        vec![StudentPilotPrivilege::new(
            solo.clone(),
            "Solo flight",
            "rule 1",
            APPROVAL,
            vec![part("circuit"), part("local")],
            vec![
                requirement(
                    "number",
                    "rule 2",
                    pilot(PilotDetail::ReferenceNumber, reference_number.is_some()),
                ),
                requirement("age", "rule 3", pilot(PilotDetail::DateOfBirth, of_age)),
                requirement("medical", "rule 4", pilot(PilotDetail::Medical, fit))
                    .with_note("An exemption may serve."),
                requirement("check", "rule 5", self.check(logbook, as_of)),
                requirement(
                    "solo-time",
                    "rule 6",
                    RequirementResult::SoloFlightTime(self.solo_time(logbook, as_of)),
                ),
                requirement("circuit", "rule 7", self.school(logbook, "circuit", as_of)),
                requirement("local", "rule 7", self.school(logbook, "local", as_of)),
            ],
        )]
    }

    /// A `national` medical doesn't count for a student pilot.
    fn medical_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        on: Date,
        born: Date,
    ) -> bool {
        let last = self.medical_last_day_in_force(held, privilege, on, born);
        matches!(last, Some(Expiry::On(last)) if on <= last)
    }
    fn medical_last_day_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        _: Date,
        _: Date,
    ) -> Option<Expiry> {
        let student = privilege.as_str() == "student-solo";
        let counts = !(student && held.medical.as_str() == "national");
        held.date(MedicalDate::Expiry)
            .filter(|_| held.authority == self.0 && counts)
            .map(Expiry::On)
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

/// A student pilot's records.
struct Student {
    number: Option<&'static str>,
    born: Option<Date>,
    medicals: Vec<HeldMedical>,
    logbook: Logbook,
}

impl Student {
    /// Nothing recorded.
    fn new() -> Self {
        Self {
            number: None,
            born: None,
            medicals: Vec::new(),
            logbook: Logbook::default(),
        }
    }

    /// Every requirement met today, for the circuit and not for the local
    /// area: a check 5 days ago in a C172, and an hour solo since.
    fn ready() -> Self {
        let mut student = Self {
            number: Some("123"),
            born: Some(date!(2010 - 12 - 21)),
            medicals: vec![HeldMedical::new(
                id(),
                TermId::new("medical"),
                BTreeMap::from([(MedicalDate::Expiry, TODAY)]),
                Vec::new(),
            )],
            logbook: Logbook::default(),
        };
        student.fly(
            300,
            "C172",
            0,
            json!({"kind": "school", "flight": "circuit", "passed": true}),
        );
        student.fly(5, "C172", 0, json!({"kind": "check", "passed": true}));
        student.fly(4, "C172", 60, Value::Null);
        student
    }

    /// A flight `days_ago`, with `solo` minutes if any and an hour's dual if
    /// none, and an assessment on it unless `assessed` is null.
    fn fly(&mut self, days_ago: i64, designator: &str, solo: i64, assessed: Value) {
        let name = format!("e{}", self.logbook.entries.len());
        let mut parts = flight_parts(&name, Capacity::DualInstruction);
        parts.date = TODAY - Duration::days(days_ago);
        if let Subject::Flight {
            aircraft,
            sole_occupant,
            ..
        } = &mut parts.subject
        {
            *aircraft = Aircraft::new(
                AircraftType::parse(designator).unwrap(),
                c172().registration,
            );
            *sole_occupant = solo > 0;
        }
        if solo > 0 {
            parts.capacity = Capacity::PilotInCommand;
            parts.flight_time = minutes(solo);
        }
        let entry = Entry::new(parts).unwrap();
        if !assessed.is_null() {
            let mut a = assessment(&name, &entry);
            a.authority_information.insert(id(), info(assessed));
            self.logbook.assessments.push(a);
        }
        self.logbook.entries.push(entry);
    }

    /// Asked as a host asks, through the trait object.
    fn solo(&self) -> StudentPilotPrivilege {
        let authority: Box<dyn LicensingAuthority> = Box::new(MadeUp(id()));
        let mut answered = authority.student_pilot_privileges(
            self.number,
            self.born,
            &self.medicals,
            &self.logbook,
            TODAY,
        );
        assert_eq!(answered.len(), 1);
        answered.remove(0)
    }

    fn result(&self, id: &str) -> RequirementResult {
        requirement(&self.solo(), id).result.clone()
    }

    fn solo_time(&self) -> SoloFlightTimeLimit {
        match self.result("solo-time") {
            RequirementResult::SoloFlightTime(limit) => limit,
            other => panic!("{other:?}"),
        }
    }

    /// The types with a check that is current.
    fn checked_types(&self) -> Vec<String> {
        match self.result("check") {
            RequirementResult::Assessment { by_type, .. } => {
                by_type.iter().map(|(t, _)| t.to_string()).collect()
            }
            other => panic!("{other:?}"),
        }
    }
}

fn requirement<'a>(privilege: &'a StudentPilotPrivilege, id: &str) -> &'a StudentPilotRequirement {
    let mut found = privilege
        .requirements
        .iter()
        .filter(|r| r.id.as_str() == id);
    found.next().unwrap()
}

/// The parts that are met, worked out as a host does.
fn parts_met(privilege: &StudentPilotPrivilege) -> Vec<&str> {
    let met = |id: &RequirementId| requirement(privilege, id.as_str()).result.is_met();
    let parts = privilege.parts.iter();
    parts
        .filter(|part| part.rests_on.iter().all(met))
        .map(|part| part.name.as_str())
        .collect()
}

#[test]
fn a_new_student_meets_nothing_and_is_told_what_the_records_cannot_show() {
    let solo = Student::new().solo();
    assert!(solo.requirements.iter().all(|r| !r.result.is_met()));
    assert_eq!(solo.requirements.len(), 7);
    assert!(parts_met(&solo).is_empty());
    assert_eq!(solo.records_cannot_show, APPROVAL);
}

#[test]
fn a_part_is_met_when_every_requirement_it_names_is() {
    let mut student = Student::ready();
    assert_eq!(parts_met(&student.solo()), ["circuit"]);
    student.fly(
        3,
        "C172",
        0,
        json!({"kind": "school", "flight": "local", "passed": true}),
    );
    let solo = student.solo();
    assert_eq!(parts_met(&solo), ["circuit", "local"]);
    assert_eq!(solo.records_cannot_show, APPROVAL);
}

#[test]
fn each_detail_of_the_pilot_is_met_or_not_by_itself() {
    let met = |student: &Student| {
        ["number", "age", "medical"].map(|id| match student.result(id) {
            RequirementResult::Pilot { detail, met } => (detail, met),
            other => panic!("{other:?}"),
        })
    };
    let expected = |number, age, medical| {
        [
            (PilotDetail::ReferenceNumber, number),
            (PilotDetail::DateOfBirth, age),
            (PilotDetail::Medical, medical),
        ]
    };
    let mut student = Student::ready();
    assert_eq!(met(&student), expected(true, true, true));
    student.born = Some(date!(2010 - 12 - 22)); // 16 tomorrow
    assert_eq!(met(&student), expected(true, false, true));
    student.number = None;
    assert_eq!(met(&student), expected(false, false, true));
    let yesterday = TODAY - Duration::days(1);
    student.medicals[0].dates = BTreeMap::from([(MedicalDate::Expiry, yesterday)]);
    assert_eq!(met(&student), expected(false, false, false));
}

#[test]
fn a_medical_is_in_force_for_the_privilege_only_where_it_meets_its_requirement() {
    let authority = MadeUp(id());
    let mut student = Student::ready();
    let yesterday = TODAY - Duration::DAY;
    for (kind, expiry, counts) in [
        ("medical", TODAY, true),
        ("medical", yesterday, true),
        ("national", TODAY, false),
    ] {
        student.medicals[0].medical = TermId::new(kind);
        student.medicals[0].dates = BTreeMap::from([(MedicalDate::Expiry, expiry)]);
        let (solo, held) = (student.solo(), &student.medicals[0]);
        let born = student.born.unwrap();
        let met = requirement(&solo, "medical").result.is_met();
        assert_eq!(met, counts && expiry == TODAY, "{held:?}");
        let in_force = authority.medical_in_force(held, &solo.id, TODAY, born);
        assert_eq!(in_force, met, "{held:?}");
        let last = authority.medical_last_day_in_force(held, &solo.id, TODAY, born);
        assert_eq!(last, counts.then_some(Expiry::On(expiry)), "{held:?}");
    }
}

#[test]
fn a_check_is_met_while_current_in_at_least_one_type_and_names_each() {
    let mut student = Student::ready();
    assert_eq!(student.checked_types(), ["C172"]);
    student.fly(19, "P28A", 0, json!({"kind": "check", "passed": true}));
    student.fly(20, "C152", 0, json!({"kind": "check", "passed": true}));
    student.fly(1, "DA40", 0, json!({"kind": "check", "passed": false}));
    assert_eq!(student.checked_types(), ["C172", "P28A"]);
    assert!(student.result("check").is_met());

    let mut lapsed = Student::new();
    lapsed.fly(20, "C152", 0, json!({"kind": "check", "passed": true}));
    assert!(lapsed.checked_types().is_empty());
    assert!(!lapsed.result("check").is_met());
}

#[test]
fn a_check_whose_type_cannot_be_listed_does_not_meet_it() {
    let passed = json!({"kind": "check", "passed": true});
    let mut undesignated = Student::new();
    undesignated.fly(1, "ZZZZ", 0, passed.clone());

    let mut in_a_device = Student::new();
    let mut parts = session_parts("s", Capacity::DualInstruction);
    parts.date = TODAY - Duration::days(1);
    let session = Entry::new(parts).unwrap();
    let mut check = assessment("s", &session);
    check
        .authority_information
        .insert(id(), info(passed.clone()));
    in_a_device.logbook.assessments.push(check);
    in_a_device.logbook.entries.push(session);

    for mut student in [undesignated, in_a_device] {
        assert!(student.checked_types().is_empty());
        assert!(!student.result("check").is_met());

        student.fly(5, "C172", 0, passed.clone());
        assert_eq!(student.checked_types(), ["C172"]);
        let RequirementResult::Assessment { result, .. } = student.result("check") else {
            panic!("not an assessment")
        };
        assert!(result.is_current());
        assert_eq!(result.found, 1); // the listed type's alone
    }
}

#[test]
fn an_assessment_that_never_expires_stays_met() {
    let RequirementResult::Assessment {
        result, by_type, ..
    } = Student::ready().result("circuit")
    else {
        panic!("not an assessment")
    };
    assert_eq!(result.expiry, Some(Expiry::Never));
    assert!(by_type.is_empty());
}

#[test]
fn solo_flight_time_is_used_of_the_limit_since_the_last_check_passed() {
    let mut student = Student::ready();
    let since = Some(TODAY - Duration::days(5));
    let time = |used| SoloFlightTimeLimit {
        since,
        used: minutes(used),
        limit: minutes(120),
    };
    assert_eq!(student.solo_time(), time(60));
    student.fly(3, "C172", 59, Value::Null);
    assert_eq!(student.solo_time(), time(119));
    assert!(student.result("solo-time").is_met());
    student.fly(2, "C172", 1, Value::Null);
    assert_eq!(student.solo_time(), time(120));
    assert!(!student.result("solo-time").is_met());

    student.fly(1, "C172", 0, json!({"kind": "check", "passed": true}));
    assert_eq!(student.solo_time().used, minutes(0));
    assert!(student.result("solo-time").is_met());
}

#[test]
fn the_time_left_is_never_below_zero_and_none_started_is_not_met() {
    let used = |since, used| SoloFlightTimeLimit {
        since,
        used: minutes(used),
        limit: minutes(120),
    };
    let cases = [
        (0, 120, true),
        (119, 1, true),
        (120, 0, false),
        (150, 0, false),
    ];
    for (minutes_used, left, met) in cases {
        let limit = used(Some(TODAY), minutes_used);
        assert_eq!((limit.left(), limit.is_met()), (minutes(left), met));
        assert!(!used(None, minutes_used).is_met());
    }
}

#[test]
fn a_note_is_kept_and_a_blank_one_is_none() {
    let solo = Student::new().solo();
    let medical = requirement(&solo, "medical").clone();
    assert_eq!(medical.note.as_deref(), Some("An exemption may serve."));
    assert_eq!(medical.with_note(" \t").note, None);
    assert_eq!(requirement(&solo, "age").note, None);
}

#[test]
fn the_answers_find_the_flights_with_an_assessment_of_the_kind() {
    let mut student = Student::ready();
    student.fly(
        1,
        "C172",
        0,
        json!({"kind": "check", "passed": false, "_version": 1}),
    );
    let RequirementResult::Assessment { answers, .. } = student.result("check") else {
        panic!("not an assessment")
    };
    let of_kind = student.logbook.assessments.iter().filter(|a| {
        let information = &a.authority_information[&id()];
        information.holds_answers(&answers)
    });
    let entries: Vec<_> = of_kind.map(|a| a.entry.as_str()).collect();
    assert_eq!(entries, ["e1", "e3"]); // passed or not, and not the school's
}

#[test]
fn information_holds_answers_when_it_has_every_one_the_version_aside() {
    let stored = info(json!({"kind": "school", "flight": "local", "passed": true, "_version": 2}));
    let cases = [
        (json!({"kind": "school"}), true),
        (json!({"kind": "school", "flight": "local"}), true),
        (json!({"kind": "school", "_version": 1}), true),
        (json!({"kind": "school", "flight": "circuit"}), false),
        (json!({"kind": "school", "other": null}), false),
        (json!({}), false),
        (json!({"_version": 2}), false),
        (json!(null), false),
    ];
    for (answers, holds) in cases {
        let answers = info(answers);
        assert_eq!(stored.holds_answers(&answers), holds, "{answers:?}");
        assert!(!info(json!(null)).holds_answers(&answers));
    }
}
