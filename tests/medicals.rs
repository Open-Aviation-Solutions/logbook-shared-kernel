// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::collections::{BTreeMap, BTreeSet};

use icao_shared_kernel::{MedicalAssessmentClass, MinimumAges};
use logbook_shared_kernel::authority::window::add_months_clamped;
use logbook_shared_kernel::{
    AircraftCharacteristic, AircraftDescription, AuthorityId, AuthoritySpecificInformation,
    AuthorityTotal, Classification, CurrencyResult, DateRange, Entry, Expiry, HeldMedical,
    LicenceTitleTerm, LicensingAuthority, Logbook, MedicalDate, MedicalTerm, Privilege,
    PrivilegeId, PrivilegePart, Problem, Questions, Record, Requirement, RequirementId, Term,
    TermId,
};
use time::macros::date;
use time::{Date, Duration};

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

/// The day the exemption that [`MadeUp`]'s declaration is used through ends.
const EXEMPTION_ENDS: Date = date!(2027 - 02 - 08);

/// The day a later exemption takes up that `replaced` is used through.
const REPLACED_FROM: Date = date!(2027 - 03 - 01);

/// An authority with a rule of its own for each kind of end a medical may
/// have, none of them a State's:
///
/// - `certificate`: through its expiry, or for hire through 30 days before it;
/// - `declaration`: before its renewal date, and through [`EXEMPTION_ENDS`];
/// - `replaced`: the same, and again from [`REPLACED_FROM`], after a gap;
/// - `signed`: 24 months from signing, or 12 for a pilot of 60 on the day;
/// - `open`: from its issue, with no end;
/// - `dated`: from its issue through its expiry.
struct MadeUp(AuthorityId);

impl LicensingAuthority for MadeUp {
    fn medical_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        on: Date,
        born: Date,
    ) -> bool {
        let is = |which, rule: &dyn Fn(Date) -> bool| held.date(which).is_some_and(rule);
        match held.medical.as_str() {
            "certificate" => is(MedicalDate::Expiry, &|expiry| {
                on + Duration::days(notice(privilege)) <= expiry
            }),
            "declaration" => is(MedicalDate::Renewal, &|renewal| {
                on < renewal && on <= EXEMPTION_ENDS
            }),
            "replaced" => is(MedicalDate::Renewal, &|renewal| {
                on < renewal && (on <= EXEMPTION_ENDS || REPLACED_FROM <= on)
            }),
            "signed" => is(MedicalDate::Signing, &|signed| {
                let is_60 = on >= months_after(born, 60 * 12);
                let months = if is_60 { 12 } else { 24 };
                (signed..=months_after(signed, months)).contains(&on)
            }),
            "open" => is(MedicalDate::Issue, &|issued| issued <= on),
            "dated" => {
                is(MedicalDate::Issue, &|issued| issued <= on)
                    && is(MedicalDate::Expiry, &|expiry| on <= expiry)
            }
            _ => false,
        }
    }
    fn medical_last_day_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        on: Date,
        born: Date,
    ) -> Option<Expiry> {
        let last = match held.medical.as_str() {
            "certificate" => held.date(MedicalDate::Expiry)? - Duration::days(notice(privilege)),
            "declaration" => {
                let before = held.date(MedicalDate::Renewal)?.previous_day()?;
                before.min(EXEMPTION_ENDS)
            }
            "replaced" => {
                let before = held.date(MedicalDate::Renewal)?.previous_day()?;
                if on.min(before) >= REPLACED_FROM {
                    before
                } else {
                    before.min(EXEMPTION_ENDS)
                }
            }
            "signed" => {
                let signed = held.date(MedicalDate::Signing).filter(|day| *day <= on)?;
                let before_60 = months_after(born, 60 * 12).previous_day()?;
                before_60.clamp(months_after(signed, 12), months_after(signed, 24))
            }
            "open" => {
                let issued = held.date(MedicalDate::Issue)?;
                return (issued <= on).then_some(Expiry::Never);
            }
            "dated" => {
                let issued = held.date(MedicalDate::Issue)?;
                let expiry = held.date(MedicalDate::Expiry)?;
                return (issued <= on && issued <= expiry).then_some(Expiry::On(expiry));
            }
            _ => return None,
        };
        Some(Expiry::On(last))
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

/// How many days before its expiry a certificate ends for `privilege`.
fn notice(privilege: &PrivilegeId) -> i64 {
    if privilege.as_str() == "hire" {
        30
    } else {
        0
    }
}

fn months_after(day: Date, months: i32) -> Date {
    add_months_clamped(day, months).unwrap()
}

/// Every day from `first` through `last`.
fn days(first: Date, last: Date) -> impl Iterator<Item = Date> {
    std::iter::successors(Some(first), |day| day.next_day()).take_while(move |day| *day <= last)
}

/// The last day in force that [`MadeUp`] gives on `on`, having checked it
/// against `medical_in_force` by the rule the two are to agree by.
fn last_day(held: &HeldMedical, privilege: &str, on: Date, born: Date) -> Option<Expiry> {
    let made_up = MadeUp(authority());
    let privilege = PrivilegeId::new(privilege);
    let in_force = |day| made_up.medical_in_force(held, &privilege, day, born);
    let given = made_up.medical_last_day_in_force(held, &privilege, on, born);
    let far = Duration::days(1000);
    let agrees = match given {
        Some(Expiry::On(last)) if on <= last => {
            days(on, last).all(in_force) && !in_force(last + Duration::DAY)
        }
        Some(Expiry::On(last)) => in_force(last) && !days(last + Duration::DAY, on).any(in_force),
        Some(Expiry::Never) => days(on, on + far).all(in_force),
        None => !days(on - far, on).any(in_force),
    };
    assert!(agrees, "{held:?} on {on}: {given:?}");
    given
}

/// Asserts that `held` is last in force on `last`, asked on each day from
/// `first` through `through`.
fn assert_ends(
    held: &HeldMedical,
    privilege: &str,
    born: Date,
    first: Date,
    through: Date,
    last: Date,
) {
    for on in days(first, through) {
        let given = last_day(held, privilege, on, born);
        assert_eq!(given, Some(Expiry::On(last)), "on {on}");
    }
}

#[test]
fn the_last_day_in_force_agrees_with_whether_it_is_in_force_on_each_day_around_it() {
    let born = date!(2000 - 01 - 01);
    // Months before every end here, and more than a year after.
    let (first, through) = (date!(2026 - 01 - 01), date!(2028 - 12 - 31));

    // An expiry that counts itself, and an end sooner for one privilege.
    let expiry = date!(2027 - 03 - 31);
    let sooner = date!(2027 - 03 - 01);
    let certificate = held("certificate", [(MedicalDate::Expiry, expiry)]);
    assert_ends(&certificate, "private", born, first, through, expiry);
    assert_ends(&certificate, "hire", born, first, through, sooner);

    // A renewal date, which doesn't count itself, and the exemption's end.
    for (renewal, last) in [
        (date!(2026 - 12 - 25), date!(2026 - 12 - 24)),
        (EXEMPTION_ENDS, date!(2027 - 02 - 07)),
        (date!(2027 - 02 - 09), EXEMPTION_ENDS),
        (date!(2031 - 12 - 25), EXEMPTION_ENDS),
    ] {
        let declaration = held("declaration", [(MedicalDate::Renewal, renewal)]);
        assert_ends(&declaration, "private", born, first, through, last);
    }

    // From signing, for a pilot who turns 60 before then, in its first year,
    // in its second, and after it ends.
    let on = date!(2025 - 03 - 10);
    let signed = held("signed", [(MedicalDate::Signing, on)]);
    for (turns_60, last) in [
        (date!(2020 - 01 - 01), date!(2026 - 03 - 10)),
        (date!(2025 - 09 - 01), date!(2026 - 03 - 10)),
        (date!(2026 - 09 - 01), date!(2026 - 08 - 31)),
        (date!(2060 - 01 - 01), date!(2027 - 03 - 10)),
    ] {
        let born = months_after(turns_60, -60 * 12);
        assert_ends(&signed, "private", born, on, through, last);
    }
}

#[test]
fn the_last_day_in_force_is_before_a_gap_until_it_is_in_force_again() {
    let born = date!(2000 - 01 - 01);
    let (first, through) = (date!(2026 - 01 - 01), date!(2028 - 12 - 31));
    let gap_ends = REPLACED_FROM - Duration::DAY;

    let twice = held("replaced", [(MedicalDate::Renewal, date!(2028 - 06 - 01))]);
    assert_ends(&twice, "private", born, first, gap_ends, EXEMPTION_ENDS);
    let last = date!(2028 - 05 - 31);
    assert_ends(&twice, "private", born, REPLACED_FROM, through, last);

    // Renewal due in the gap: never in force again.
    let once = held("replaced", [(MedicalDate::Renewal, date!(2027 - 02 - 20))]);
    assert_ends(&once, "private", born, first, through, EXEMPTION_ENDS);
}

#[test]
fn no_last_day_is_given_before_the_first_or_when_it_is_never_in_force_and_never_with_no_end() {
    let born = date!(2000 - 01 - 01);
    let first = date!(2026 - 06 - 01);
    let before = first - Duration::DAY;
    let through = date!(2028 - 12 - 31);
    let signed = held("signed", [(MedicalDate::Signing, first)]);
    assert_eq!(last_day(&signed, "private", before, born), None);
    let last = Some(Expiry::On(date!(2028 - 06 - 01)));
    assert_eq!(last_day(&signed, "private", first, born), last);

    let open = held("open", [(MedicalDate::Issue, first)]);
    assert_eq!(last_day(&open, "private", before, born), None);
    for on in days(first, through) {
        let given = last_day(&open, "private", on, born);
        assert_eq!(given, Some(Expiry::Never), "on {on}");
    }

    let dated = |expiry| {
        let dates = [(MedicalDate::Issue, first), (MedicalDate::Expiry, expiry)];
        held("dated", dates)
    };
    let last = date!(2027 - 05 - 31);
    let year = dated(last);
    assert_eq!(last_day(&year, "private", before, born), None);
    assert_ends(&year, "private", born, first, through, last);
    // An expiry before the issue leaves no day.
    let no_day = dated(before);
    for on in days(date!(2026 - 01 - 01), through) {
        assert_eq!(last_day(&no_day, "private", on, born), None, "on {on}");
    }

    let kinds = [
        "certificate",
        "declaration",
        "replaced",
        "signed",
        "open",
        "dated",
    ];
    let dateless = kinds.map(|medical| held(medical, []));
    let not_accepted = held("overseas", [(MedicalDate::Expiry, first)]);
    for held in dateless.iter().chain([&not_accepted]) {
        assert_eq!(last_day(held, "private", first, born), None);
    }
}

fn held<const N: usize>(medical: &str, dates: [(MedicalDate, Date); N]) -> HeldMedical {
    HeldMedical::new(authority(), TermId::new(medical), dates.into(), Vec::new())
}
