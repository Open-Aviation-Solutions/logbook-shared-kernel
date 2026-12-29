// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::collections::BTreeSet;

use icao_shared_kernel::MinimumAges;
use logbook_shared_kernel::{
    AircraftCharacteristic, AircraftDescription, AuthorityId, AuthoritySpecificInformation,
    AuthorityTotal, Classification, CurrencyResult, DateRange, Expiry, LicenceProblem,
    LicenceProblemAt, LicenceTitleId, LicenceTitleTerm, LicensingAuthority, Logbook,
    MedicalCaution, Privilege, Problem, ProblemKind, Questions, Record, Requirement, RequirementId,
    Term, TermId,
};
use time::Date;

/// An authority that leaves `licence_problems`, `class_ratings_for`,
/// `medical_cautions`, `student_pilot_privileges`, `requirements_for_grant` and
/// `recordable_requirements` as they are.
struct Plain(AuthorityId);

macro_rules! rest {
    () => {
        fn id(&self) -> &AuthorityId {
            &self.0
        }
        fn counts(&self, _: &logbook_shared_kernel::Entry) -> bool {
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
        fn medical_in_force(
            &self,
            _: &logbook_shared_kernel::HeldMedical,
            _: &logbook_shared_kernel::PrivilegeId,
            _: Date,
            _: Date,
        ) -> bool {
            false
        }
        fn medical_last_day_in_force(
            &self,
            _: &logbook_shared_kernel::HeldMedical,
            _: &logbook_shared_kernel::PrivilegeId,
            _: Date,
            _: Date,
        ) -> Option<Expiry> {
            None
        }
        fn requirements_for(&self, _: &BTreeSet<TermId>) -> Vec<Requirement> {
            Vec::new()
        }

        fn privileges_for(&self, _: &BTreeSet<TermId>) -> Vec<Privilege> {
            Vec::new()
        }
        fn requirements(&self) -> Vec<Requirement> {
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
    };
}

impl LicensingAuthority for Plain {
    rest!();
}

fn id() -> AuthorityId {
    AuthorityId::new("XX", "TEST").unwrap()
}

#[test]
fn an_authority_that_does_not_override_it_has_no_problems() {
    let a: Box<dyn LicensingAuthority> = Box::new(Plain(id()));
    assert!(a
        .licence_problems(&[LicenceTitleId::National(TermId::new("own"))], &[])
        .is_empty());
}

#[test]
fn an_authority_that_does_not_override_it_has_no_class_ratings_for_a_title() {
    let a: Box<dyn LicensingAuthority> = Box::new(Plain(id()));
    assert!(a
        .class_ratings_for(&LicenceTitleId::National(TermId::new("own")))
        .is_empty());
}

#[test]
fn a_licence_problem_keeps_what_it_is_given() {
    let at = LicenceProblemAt::RatingOrEndorsement(TermId::new("rating"));
    let p = LicenceProblem::new(at.clone(), ProblemKind::Refusal, "no endorsement", "reg 2");
    assert_eq!(p.at, at);
    assert_eq!(p.kind, ProblemKind::Refusal);
    assert_eq!(p.text, "no endorsement");
    assert_eq!(p.regulation, "reg 2");
    assert_eq!(p.report_leaves_out, None);
}

#[test]
fn a_blank_note_of_what_the_report_leaves_out_is_none() {
    let p = LicenceProblem::new(
        LicenceProblemAt::Licence,
        ProblemKind::Warning,
        "t",
        "reg 2",
    )
    .with_report_leaves_out(" \t");
    assert_eq!(p.report_leaves_out, None);
}

#[test]
fn a_licence_problem_may_say_what_the_report_leaves_out() {
    let p = LicenceProblem::new(
        LicenceProblemAt::Licence,
        ProblemKind::Warning,
        "t",
        "reg 2",
    )
    .with_report_leaves_out("the proficiency check");
    assert_eq!(
        p.report_leaves_out.as_deref(),
        Some("the proficiency check")
    );
}

#[test]
fn an_authority_that_does_not_override_it_has_no_medical_cautions() {
    let a: Box<dyn LicensingAuthority> = Box::new(Plain(id()));
    let d = Date::from_calendar_date(2026, time::Month::December, 6).unwrap();
    assert!(a
        .medical_cautions(&[LicenceTitleId::National(TermId::new("own"))], &[], d, d)
        .is_empty());
}

#[test]
fn an_authority_that_does_not_override_it_has_no_student_pilot_privileges() {
    let a: Box<dyn LicensingAuthority> = Box::new(Plain(id()));
    let d = Date::from_calendar_date(2026, time::Month::December, 6).unwrap();
    assert!(a
        .student_pilot_privileges(Some("123"), Some(d), &[], &Logbook::default(), d)
        .is_empty());
}

#[test]
fn an_authority_that_does_not_override_them_has_no_requirements_for_grant_or_recordable_ones() {
    let a: Box<dyn LicensingAuthority> = Box::new(Plain(id()));
    let d = Date::from_calendar_date(2026, time::Month::December, 6).unwrap();
    assert!(a
        .requirements_for_grant(
            &BTreeSet::new(),
            Some("123"),
            Some(d),
            &[],
            &[],
            &Logbook::default(),
            d
        )
        .is_empty());
    assert!(a.recordable_requirements().is_empty());
}

#[test]
fn a_medical_caution_keeps_what_it_is_given() {
    let c = MedicalCaution::new("class 2 only", "reg 3");
    assert_eq!(c.text, "class 2 only");
    assert_eq!(c.regulation, "reg 3");
}
