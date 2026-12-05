// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::collections::BTreeMap;

use icao_shared_kernel::MedicalAssessmentClass;
use logbook_shared_kernel::{
    AuthorityId, HeldMedical, MedicalDate, MedicalTerm, Privilege, PrivilegeId, PrivilegePart,
    Term, TermId,
};
use time::macros::date;

fn term(id: &str) -> Term {
    Term {
        id: TermId::new(id),
        name: id.into(),
    }
}

fn authority() -> AuthorityId {
    AuthorityId::new("XX", "TEST").unwrap()
}

#[test]
fn an_annex_1_class_gives_its_term_and_dates_and_no_limits() {
    let class_2 = MedicalTerm::Annex1 {
        class: MedicalAssessmentClass::Class2,
        term: term("class-2"),
        dates: vec![MedicalDate::Expiry],
    };
    assert_eq!(class_2.term(), &term("class-2"));
    assert_eq!(class_2.dates(), [MedicalDate::Expiry]);
    assert_eq!(class_2.limits(), None);
}

#[test]
fn an_own_kind_gives_its_limits() {
    let own = MedicalTerm::National {
        term: term("basic"),
        dates: vec![MedicalDate::Examination, MedicalDate::Issue],
        limits: Some("no more than 5 persons on board".into()),
    };
    assert_eq!(own.term(), &term("basic"));
    assert_eq!(own.dates(), [MedicalDate::Examination, MedicalDate::Issue]);
    assert_eq!(own.limits(), Some("no more than 5 persons on board"));
}

#[test]
fn a_held_medical_gives_the_dates_its_document_gives() {
    let held = HeldMedical::new(
        authority(),
        TermId::new("class-2"),
        BTreeMap::from([(MedicalDate::Expiry, date!(2027 - 03 - 31))]),
        vec!["Must wear corrective lenses".into()],
    );
    assert_eq!(held.date(MedicalDate::Expiry), Some(date!(2027 - 03 - 31)));
    assert_eq!(held.date(MedicalDate::Examination), None);
}

#[test]
fn a_privilege_needs_no_medical_until_it_is_given_some() {
    let privilege = Privilege::new(
        PrivilegeId::new("day-vfr"),
        "By day under the VFR",
        term("aeroplane"),
        vec![PrivilegePart::new("As pilot in command", vec![])],
    );
    assert!(privilege.medicals.is_empty());
    let other = AuthorityId::new("YY", "OTHER").unwrap();
    let medicals = vec![
        (authority(), TermId::new("class-2")),
        (other, TermId::new("overseas")),
    ];
    assert_eq!(privilege.with_medicals(medicals.clone()).medicals, medicals);
}
