// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The interface through which a licensing authority supplies its rules to
//! the logbook, and what those rules are written over: the accumulators that
//! fold a logbook into a result in one pass, the currency checks and their
//! event window, the totals, and the description of an authority's
//! questions.
//!
//! Every name, label and text an authority fills in here is its own, in its
//! regulation's words: only the authority knows them.

mod accumulator;
mod currency;
mod entry_fields;
mod event_window;
mod licence_titles;
mod medicals;
mod migration;
mod questions;
mod requirements_for_grant;
mod student_pilot;
mod totals;
pub mod window;

use std::collections::BTreeSet;

use icao_shared_kernel::{FlightDuration, Licence, MinimumAges};
use time::Date;

use crate::entry::{
    AircraftCharacteristic, AircraftDescription, Assessment, AuthorityId,
    AuthoritySpecificInformation, Entry, Logbook, Record,
};

pub use accumulator::{run, run_assessments, AssessmentAccumulator, EntryAccumulator};
pub use currency::{AssessmentCurrencyCheck, Contribution, CurrencyCheck, CurrencyResult, Expiry};
pub use entry_fields::{entry_field_applies, EntryField};
pub use event_window::EventWindow;
pub use licence_titles::{
    licence_title_problems, HeldLicenceTitle, LicenceTitleId, LicenceTitleProblem, LicenceTitleTerm,
};
pub use medicals::{HeldMedical, MedicalDate, MedicalTerm};
pub use migration::MigrationRefused;
pub use questions::{
    Answer, Choice, ChoiceGroup, ChoiceKind, ChoicesLabels, Condition, Question, Questions,
    QuestionsError,
};
pub use requirements_for_grant::{
    RecordableRequirement, RecordableRequirementKind, RequirementForGrant, RequirementMet,
    RequirementsForGrant, RequirementsForGrantId,
};
pub use student_pilot::{
    PilotDetail, RequirementResult, SoloFlightTimeLimit, StudentPilotPrivilege,
    StudentPilotRequirement,
};
pub use totals::{DateRange, Measure, Total};

/// A licensing authority's rules, as the logbook calls them, for one
/// authority.
///
/// Object-safe, so a host holds `Box<dyn LicensingAuthority>`, one for each
/// authority the pilot holds a licence from, found by [`id`]. That is why
/// authority-specific information crosses this interface as JSON and not as
/// an associated type. Rules that several authorities issue are built once
/// for each authority, each object holding its authority's id.
///
/// [`id`]: LicensingAuthority::id
pub trait LicensingAuthority {
    /// The authority whose licences these rules serve, and whose
    /// information on a record they read and check.
    fn id(&self) -> &AuthorityId;

    /// Whether an entry counts under these rules at all. [`run`] applies it
    /// once, before any accumulator sees an entry.
    fn counts(&self, entry: &Entry) -> bool;

    /// What an aircraft counts as under these rules, and what they require
    /// to fly it, from its type's description and its airframe's
    /// characteristics. `None`: it cannot say.
    ///
    /// A characteristic that the aircraft's category does not use (skis on
    /// a helicopter, say) is not a problem: it is a physical fact, and the
    /// rules simply require nothing for it.
    ///
    /// A session's simulated type is classified with the characteristics
    /// recorded for the session ([`Simulated::characteristics`](crate::entry::Simulated::characteristics)).
    fn classify(
        &self,
        aircraft: &AircraftDescription,
        characteristics: &BTreeSet<AircraftCharacteristic>,
    ) -> Option<Classification>;

    /// Every title of licence the authority issues, of either kind: an Annex 1
    /// title under the authority's own term for it, or one of its own. An
    /// Annex 1 title left out is one the authority does not issue. The titles
    /// are in the authority's order, the one in which a host offers them.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// no title is listed twice, and no two titles, Annex 1's and its own alike,
    /// share a term id.
    fn licence_titles(&self) -> Vec<LicenceTitleTerm>;

    /// Every rating and endorsement the authority issues, each by its id and
    /// its name in the authority's words, in the authority's order. A host
    /// may match the ones a pilot holds against what an aircraft requires
    /// ([`Classification::requires`]) by equal ids, to show whether they are
    /// held: a requirement is held when any one of its terms
    /// ([`RatingRequirement::any_of`]) is. The checks stay the authority's own.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// no id is listed twice, no id is also a title of licence's
    /// ([`licence_titles`](LicensingAuthority::licence_titles)), and a
    /// [`TermId`] that `requires` gives is one of these.
    fn ratings_and_endorsements(&self) -> Vec<Term>;

    /// The class ratings that go with one title of licence: those that a
    /// holder of `title` can be granted by holding it, by their ids. They are
    /// in the title's category, and leave out one that needs another licence (a
    /// multi-engine aeroplane class rating with a recreational pilot licence,
    /// CASR 1998 reg 61.750(2), say). A host offers them when the pilot records
    /// the title, to record one with it.
    ///
    /// It says what can be held, not what must be: whether the lack of one is a
    /// problem is [`licence_problems`](LicensingAuthority::licence_problems)'s.
    /// It answers for `title` alone, so a pilot who holds several may hold a
    /// class rating that goes with another of them.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each is one of
    /// [`ratings_and_endorsements`](LicensingAuthority::ratings_and_endorsements),
    /// in its order and given once; and a title with no class ratings in its
    /// category, or that the authority does not issue, answers none.
    ///
    /// None by default.
    fn class_ratings_for(&self, title: &LicenceTitleId) -> Vec<TermId> {
        let _ = title;
        Vec::new()
    }

    /// The minimum age at which each Annex 1 title is first issued, under
    /// these rules: required, so an authority states its ages even where they
    /// are Annex 1's ([`MinimumAges::default`]). A host builds the
    /// [`Pilot`](icao_shared_kernel::Pilot) with
    /// `Pilot::with_minimum_ages` (or `Pilot::deserialize_with`), giving it a
    /// function from each licence's issuing State and authority to that
    /// authority's `minimum_ages()`; the ages of each licence are then
    /// checked against its own authority's. That checks the Annex 1 titles'
    /// ages (`Licence::new` refuses a title listed twice). The own titles'
    /// ages are in [`licence_titles`](LicensingAuthority::licence_titles).
    fn minimum_ages(&self) -> MinimumAges;

    /// Every kind of medical the authority issues or accepts, of either kind:
    /// an Annex 1 class of Medical Assessment under the authority's own term
    /// for it, or one of its own, in the authority's order. A held medical
    /// ([`HeldMedical::medical`]) and a privilege's
    /// [`medicals`](Privilege::medicals) name one by its term's id.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// no two medicals share a term id.
    ///
    /// None by default.
    fn medicals(&self) -> Vec<MedicalTerm> {
        Vec::new()
    }

    /// The types of instrument approach procedure the authority declares
    /// beyond ICAO's ([`ApproachType`](crate::entry::ApproachType)), each by
    /// its id and its name in the authority's words, in the authority's
    /// order. No ICAO type stands behind one, so it has no 2D or 3D class.
    /// An entry's approach names one as
    /// [`ApproachProcedure::Authority`](crate::entry::ApproachProcedure::Authority),
    /// as decided on logbook-shared-kernel#81, and the authority's own checks
    /// read it by matching both its `authority` to
    /// [`id`](LicensingAuthority::id) and its `id`: a [`TermId`] means
    /// something only within its own authority.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// no id is listed twice. Nothing more is promised. No type is meant to
    /// be one of ICAO's under another name, since a check that counts ICAO's
    /// types would then miss it, but nothing ensures it; and an id may also
    /// be a rating's, an endorsement's or a title of licence's, so a host
    /// tells them apart by where the id is used, not by the id alone.
    ///
    /// None by default.
    fn approach_types(&self) -> Vec<Term> {
        Vec::new()
    }

    /// The requirements that the pilot records as met, with a date: an
    /// aeronautical knowledge examination passed (CASR 1998 reg 61.475(2)(a)),
    /// or general English language proficiency (reg 61.265), say. These are
    /// what the pilot can record, whether recorded yet or not. Each is given by
    /// its id, its kind ([`RecordableRequirementKind`]), its name in the
    /// authority's words and its regulation, in the authority's order. The host
    /// offers them, under those names, for the pilot to record one with the day
    /// the whole requirement was met ([`RequirementMet`]).
    ///
    /// They are not all that a licence requires. Requirements worked out from
    /// the logbook, the medical or the date of birth (hours, age) are never
    /// among them: those are only rows of
    /// [`requirements_for_grant`](LicensingAuthority::requirements_for_grant).
    /// Nor is a demonstration of skill (a flight test), which is an
    /// [`Assessment`] on its flight.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// no id is listed twice, and a
    /// [`Recordable`](RequirementResult::Recordable) result names one of these.
    /// An id may also be another kind of term's, so a host tells them apart by
    /// where the id is used, not by the id alone.
    ///
    /// None by default.
    fn recordable_requirements(&self) -> Vec<RecordableRequirement> {
        Vec::new()
    }

    /// Whether `held` is in force for the privilege `privilege` on `on`, for a
    /// pilot born on `date_of_birth`: the authority's rules over the dates the
    /// medical's document gives, the pilot's age, whether the day its document
    /// gives as its end counts, the end of an exemption the medical is used
    /// through, and the operation the privilege is for (a medical may lapse
    /// sooner for one privilege than for another).
    ///
    /// The host asks the authority whose privilege it is, one of
    /// [`privileges_for`](LicensingAuthority::privileges_for) or of
    /// [`student_pilot_privileges`](LicensingAuthority::student_pilot_privileges).
    ///
    /// For one of `privileges_for`, it asks about a held medical that the
    /// privilege lists in its [`medicals`](Privilege::medicals), which may be
    /// another authority's (a certificate of validation resting on an overseas
    /// medical certificate, CASR 1998 reg 61.300, say): the authority that
    /// listed it is the one that answers for it. What it answers for a medical
    /// the privilege does not list is not specified.
    ///
    /// To record such a medical, though, a host needs its [`MedicalTerm`], and
    /// today that comes only from the medical's own authority's
    /// [`medicals`](LicensingAuthority::medicals). A host without that
    /// authority's crate cannot record it, so the privilege cannot be allowed.
    /// Closing this gap is deferred to
    /// [#79](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/79).
    ///
    /// A student pilot's privilege lists no medicals, so for one the host may
    /// ask about any held medical of the authority's own; what it answers for
    /// another authority's is not specified. The answers agree with the
    /// privilege's own results: a medical that the authority does not count
    /// towards its medical requirement is not in force for it. The authority
    /// keeps this, and nothing checks it.
    ///
    /// It answers false when `held` lacks a date its kind gives
    /// ([`MedicalTerm::dates`]), which nothing checks where the held medical is
    /// built, and when `on` is before the date of the examination, issue,
    /// signing or declaration it gives. Answering false makes every privilege
    /// that lists only this medical read as not allowed.
    ///
    /// An extension is not worked out here: the host records it as the new
    /// date on the held medical.
    ///
    /// The last day it is in force is
    /// [`medical_last_day_in_force`](LicensingAuthority::medical_last_day_in_force)'s,
    /// which must agree with this.
    fn medical_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        on: Date,
        date_of_birth: Date,
    ) -> bool;

    /// The last day `held` is in force for the privilege `privilege`, without
    /// a break from `on`; or, where it is not in force on `on`, the last day
    /// before `on` that it was. A later period, after a gap, is not counted.
    /// The inputs are [`medical_in_force`](LicensingAuthority::medical_in_force)'s,
    /// and so are the privileges and medicals the host may ask about, a student
    /// pilot's privilege included.
    ///
    /// - [`On`](Expiry::On) a day no earlier than `on`: it is in force on every
    ///   day from `on` through that day, and not on the day after.
    /// - `On` a day before `on`: it was in force on that day, and is on no day
    ///   after it, through `on`.
    /// - [`Never`](Expiry::Never): it is in force on `on` and on every later day.
    /// - `None`: it is not in force on `on`, nor on any earlier day. Its first
    ///   day is yet to come, it lacks a date, its dates leave no day, or the
    ///   authority does not count it for a student pilot's privilege, say.
    ///
    /// "In force" is `medical_in_force`'s answer: the two must agree, which the
    /// authority keeps and nothing checks. A host shows this day and not one of
    /// the medical's dates: a renewal date may not count itself, and an end may
    /// be on no document (one that turns on the pilot's age, say).
    ///
    /// Required, as `medical_in_force` is, so that no answer is a guess: an
    /// authority that accepts no medical answers `None`.
    fn medical_last_day_in_force(
        &self,
        held: &HeldMedical,
        privilege: &PrivilegeId,
        on: Date,
        date_of_birth: Date,
    ) -> Option<Expiry>;

    /// The problems with the titles under one licence of this authority's, for
    /// a holder born on `date_of_birth`, `own` being the authority's own titles
    /// held under it. `licence` must be one this authority issued
    /// ([`AuthorityId::of`] the licence is [`id`](LicensingAuthority::id)):
    /// it is not checked, and another authority's would be checked against
    /// these titles. [`licence_title_problems`] over
    /// [`licence_titles`](LicensingAuthority::licence_titles).
    fn licence_title_problems(
        &self,
        licence: &Licence,
        own: &[HeldLicenceTitle],
        date_of_birth: Date,
    ) -> Vec<LicenceTitleProblem> {
        licence_title_problems(&self.licence_titles(), licence, own, date_of_birth)
    }

    /// The problems with what is held under one licence of this authority's:
    /// `titles` are its titles (Annex 1's and the authority's own, as
    /// [`LicenceTitleId`]s) and `ratings_and_endorsements` the ids of the
    /// ratings and endorsements held under it. Each problem is a refusal or a
    /// warning ([`ProblemKind`]). As for
    /// [`licence_title_problems`](LicensingAuthority::licence_title_problems),
    /// the licence must be one this authority issued, which is not checked.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each problem's `at` is one of `titles` or `ratings_and_endorsements`,
    /// or [`LicenceProblemAt::Licence`], and something missing is reported at
    /// `Licence`.
    ///
    /// None by default; it is separate from the titles' own structural
    /// problems, which `licence_title_problems` reports.
    fn licence_problems(
        &self,
        titles: &[LicenceTitleId],
        ratings_and_endorsements: &[TermId],
    ) -> Vec<LicenceProblem> {
        let _ = (titles, ratings_and_endorsements);
        Vec::new()
    }

    /// Cautions about what the pilot's medicals allow under the titles held,
    /// in the authority's own words: shown only when they apply. The names
    /// are those decided on
    /// [#86](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/86).
    ///
    /// `titles` are the titles held under this authority's licences.
    /// `medicals` are every medical the pilot holds, from any authority and
    /// expired ones included: the authority decides which count, as
    /// [`medical_in_force`](LicensingAuthority::medical_in_force) does for the
    /// medicals it accepts, so a rule that turns on a class 2 being in force
    /// and no class 1 sees a class 1 it accepts. `on` is for the authority's
    /// own check, for a holder born on `date_of_birth`; the host drops nothing
    /// by date.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each caution's `text` is not blank. The host shows equal cautions once.
    ///
    /// None by default. It is separate from
    /// [`licence_problems`](LicensingAuthority::licence_problems), which sees
    /// one licence's titles and ratings and no medicals.
    fn medical_cautions(
        &self,
        titles: &[LicenceTitleId],
        medicals: &[HeldMedical],
        on: Date,
        date_of_birth: Date,
    ) -> Vec<MedicalCaution> {
        let _ = (titles, medicals, on, date_of_birth);
        Vec::new()
    }

    /// What a passed flight test on `assessment` would have granted, by the
    /// ids the authority lists them under: a title of licence by
    /// [`licence_titles`](LicensingAuthority::licence_titles) and a rating or
    /// endorsement by
    /// [`ratings_and_endorsements`](LicensingAuthority::ratings_and_endorsements).
    /// `entry` is the entry the assessment names, and `classification` is this
    /// authority's own classification of that entry's aircraft (what
    /// [`classify`](LicensingAuthority::classify) gave for it), since a purpose
    /// may not name its grant fully: a title for the category of the flight's
    /// aircraft, say. The host passes `None` when `classify` gave `None`.
    ///
    /// Only a passed flight test grants: none for any other kind of
    /// assessment (a flight review or proficiency check renews what is held,
    /// it does not grant it), and none for a purpose that was failed. The
    /// authority reads its own information on the assessment to tell.
    ///
    /// What the host keeps, which nothing checks: `entry` is the entry the
    /// assessment names, and `classification` is what `classify` gave for that
    /// entry's aircraft.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each [`Grant`] is an id the authority lists, as a title or as a rating
    /// or endorsement respectively, and none is given twice. With no
    /// classification the authority still gives the grants it can name
    /// without one, and leaves out only those that need one.
    ///
    /// None by default.
    fn grants_from(
        &self,
        assessment: &Assessment,
        entry: &Entry,
        classification: Option<&Classification>,
    ) -> Vec<Grant> {
        let _ = (assessment, entry, classification);
        Vec::new()
    }

    /// The authority's name for the reference number it knows a pilot by
    /// (CASA's "ARN"), and where the pilot finds it, in its own words. "Reference
    /// number" is the kernel's term, as decided on
    /// logbook-shared-kernel#80; no regulation uses it. None: the host uses
    /// ICAO's term, the "serial number of the licence" (Annex 1, Chapter 5,
    /// 5.1.1.1, item III). None by default, so an implementer that has not
    /// named it is not broken.
    fn reference_number(&self) -> Option<ReferenceNumberTerm> {
        None
    }

    /// The requirements these rules check, each with its id, its name in the
    /// regulation's words, a description of what meets it, the noun its
    /// events are counted in, the set it belongs to (with that set's name and
    /// description, in the authority's words), its kind, and the regulation it
    /// is set by. Every one of them, whatever a pilot holds:
    /// [`requirements_for`](LicensingAuthority::requirements_for) answers
    /// those that apply to a pilot. A student pilot's requirements are not
    /// among them, here or in `requirements_for` or
    /// [`currency`](LicensingAuthority::currency): they come with their
    /// results from
    /// [`student_pilot_privileges`](LicensingAuthority::student_pilot_privileges).
    /// Nor are a licence's requirements for grant, which come with theirs from
    /// [`requirements_for_grant`](LicensingAuthority::requirements_for_grant).
    fn requirements(&self) -> Vec<Requirement>;

    /// The requirements that apply to a pilot who holds `held`, in the order
    /// of [`requirements`](LicensingAuthority::requirements). A requirement
    /// applies only for something held, so nothing held answers none.
    ///
    /// `held` is the id of each title of licence, rating and endorsement the
    /// pilot holds under the licences this authority issued, on the day the
    /// host asks about. An Annex 1 title (one of `Licence::titles`) is held
    /// by the id of the authority's term for it: `term().id` of the
    /// [`LicenceTitleTerm`] for that title in
    /// [`licence_titles`](LicensingAuthority::licence_titles). An own title
    /// ([`HeldLicenceTitle::title`]) and a rating or endorsement are held by
    /// their ids as they are, which are the authority's already. The host
    /// chooses the day, and leaves out what was first issued after it. An id
    /// that is wrong is not reported: it makes fewer requirements apply.
    /// What a requirement applies to is the authority's own rule (a
    /// requirement for one category of aircraft, say, may apply to any title
    /// or rating in that category); an id the authority does not issue makes
    /// nothing apply.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each requirement answered is one of `requirements`, answered once; and
    /// the members of a set apply together, so a set is answered whole or not
    /// at all, never with some of its members.
    fn requirements_for(&self, held: &BTreeSet<TermId>) -> Vec<Requirement>;

    /// The privileges a pilot who holds `held` may exercise while every
    /// requirement each part rests on is met, in the authority's order.
    /// `held` as for [`requirements_for`](LicensingAuthority::requirements_for).
    ///
    /// A privilege, in the word of Annex 1 (1.2.3, and its definition of a
    /// rating) and of CASR Part 61 (reg 61.505's heading, for one), is what a
    /// licence or a rating entitles its holder to do. Which privileges a licence and its ratings
    /// carry, and which requirements each rests on, is the authority's own
    /// knowledge: the host does not work it out from requirement ids or
    /// regulations. The authority gives no status: the host works out each
    /// part's from the [`CurrencyResult`]s it has, a part being allowed while
    /// all its requirements are current, through the earliest of their
    /// [`CurrencyResult::current_through`] dates ([`Expiry::Never`] counting
    /// as later than any date).
    ///
    /// A privilege's status includes its medical
    /// ([`medicals`](Privilege::medicals)), as it does its requirements: it is
    /// allowed only while the pilot holds one of the medicals it lists that is
    /// in force for it ([`medical_in_force`](LicensingAuthority::medical_in_force)),
    /// unless it lists none. Another pilot who stands in with a medical of
    /// their own (CASR 1998 reg 61.465, say) is a fact of the flight, and is
    /// not considered.
    ///
    /// The medicals in force for it on the day asked about allow it, each
    /// through its own last day
    /// ([`medical_last_day_in_force`](LicensingAuthority::medical_last_day_in_force);
    /// [`Expiry::Never`] is later than any date here too):
    ///
    /// - without limits, through the latest last day of those that have none
    ///   ([`MedicalTerm::limits`], in the medical's own authority's
    ///   [`medicals`](LicensingAuthority::medicals));
    /// - from the day after that, or from the start where all have limits, only
    ///   within limits, through the latest last day of them all. Each medical's
    ///   limits hold only through its own last day, and a flight keeps to those
    ///   of one medical in force on its day.
    ///
    /// The host shows the limits as text and does not evaluate them. A medical
    /// that begins later may allow more, which only asking about a later day
    /// shows.
    ///
    /// Listing a privilege here does not authorise a flight: it is what the
    /// records show, and the pilot remains responsible for checking all
    /// requirements for their particular flight. A privilege also assumes that
    /// the licence can be exercised (no suspension), which this crate knows
    /// nothing of and does not check, so the host shows it apart.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// every id in a part's `rests_on` is one of `requirements_for(held)`;
    /// every medical a privilege lists of this authority's own is one of
    /// [`medicals`](LicensingAuthority::medicals), and none is listed twice;
    /// every requirement in `requirements_for(held)` is in at least one part,
    /// so nothing the host checks drops off the privileges; every privilege
    /// has at least one part; each privilege's id is answered once; and
    /// nothing held answers none.
    ///
    /// Privileges with the same [`key`](Privilege::key) are the same privilege
    /// in different categories or classes of aircraft, so they share a `name`
    /// and each has a different `aircraft` (never two for the same aircraft
    /// under one key), and are given next to each other, so that a host groups them in order
    /// without sorting. A privilege with no key is a group of its own. The
    /// authority keeps this, and nothing checks it.
    fn privileges_for(&self, held: &BTreeSet<TermId>) -> Vec<Privilege>;

    /// What a pilot who holds no pilot licence may do as a student pilot, and
    /// where they stand against each requirement for it on `as_of`, in the
    /// authority's order. The host asks only when no pilot licence is
    /// recorded, from any authority: an empty `held` does not say so to
    /// [`privileges_for`](LicensingAuthority::privileges_for), as it is empty
    /// too for a pilot whose licences are another authority's.
    ///
    /// A student pilot's privilege, unlike those of `privileges_for`, comes
    /// from no licence or rating. The word is Annex 1's (2.2.1), which has a
    /// student pilot meet "requirements prescribed by the Contracting State
    /// concerned" and speaks of "the privileges granted" to one. The method
    /// and its types were decided on
    /// [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92).
    ///
    /// `reference_number` is the pilot's as recorded with this authority
    /// ([`reference_number`](LicensingAuthority::reference_number)), and
    /// `medicals` are every medical the pilot holds, as for
    /// [`medical_cautions`](LicensingAuthority::medical_cautions). The
    /// authority works out every result from what it is given, the medical's
    /// included, and answers a detail that is not recorded as not met. The
    /// host only shows them. It may ask
    /// [`medical_in_force`](LicensingAuthority::medical_in_force) and
    /// [`medical_last_day_in_force`](LicensingAuthority::medical_last_day_in_force)
    /// about one of these privileges, to show whether a held medical is in
    /// force and through which day, but never works out the student pilot's
    /// status from them. Their answers agree with the results here, as
    /// `medical_in_force` says.
    ///
    /// Listing one does not authorise a flight, even with every requirement
    /// met: there is also what the records cannot show
    /// ([`StudentPilotPrivilege::records_cannot_show`]). The host shows it
    /// wherever it shows the requirements themselves, whether they are met or
    /// not; a summary that leaves it out must not read as approval.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each privilege's id is answered once, and is not the id of any
    /// privilege of `privileges_for`; and no requirement's id is that of one
    /// of [`requirements`](LicensingAuthority::requirements). Two of these
    /// privileges may rest on the same requirement, which then has the same id
    /// and result in each.
    ///
    /// None by default.
    fn student_pilot_privileges(
        &self,
        reference_number: Option<&str>,
        date_of_birth: Option<Date>,
        medicals: &[HeldMedical],
        logbook: &Logbook,
        as_of: Date,
    ) -> Vec<StudentPilotPrivilege> {
        let _ = (reference_number, date_of_birth, medicals, logbook, as_of);
        Vec::new()
    }

    /// What a licence requires before it is granted, and where the pilot
    /// stands on `as_of` against each requirement that the records can show:
    /// one [`RequirementsForGrant`] for each licence the authority chooses to
    /// answer for, in its order. The host passes no target. Decided on
    /// [#94](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/94).
    ///
    /// `held` is as for
    /// [`requirements_for`](LicensingAuthority::requirements_for), and the
    /// authority decides what to leave out for it: a licence already held,
    /// say. It is empty too for a pilot whose licences are another
    /// authority's, so an empty `held` does not say that the pilot holds no
    /// licence; a host that asks only of a pilot with none checks that itself.
    ///
    /// The other inputs are those of
    /// [`student_pilot_privileges`](LicensingAuthority::student_pilot_privileges),
    /// with `requirements_met`: every requirement that the pilot has recorded
    /// as met with this authority, on any day, and only those: the host does
    /// not work out others (hours, age) to add to them. The authority works out
    /// every result, and answers what is not recorded as not met. An id that is
    /// not one of
    /// [`recordable_requirements`](LicensingAuthority::recordable_requirements)
    /// meets nothing.
    ///
    /// Every requirement listed being met does not say that the licence will
    /// be granted, or that a flight test may be taken: there is also what the
    /// records cannot show, any requirement not listed included
    /// ([`RequirementsForGrant::records_cannot_show`]). The host shows it
    /// wherever it shows the requirements themselves, whether they are met or
    /// not; a summary that leaves it out must not read as approval.
    ///
    /// What a host may rely on, which the authority keeps and nothing checks:
    /// each [`RequirementsForGrant::id`] is answered once; and no
    /// requirement's id is that of one of
    /// [`requirements`](LicensingAuthority::requirements) or of
    /// `student_pilot_privileges`. Two licences may have the same requirement,
    /// which then has the same id and result in each.
    ///
    /// None by default.
    #[allow(clippy::too_many_arguments)] // each is a record the host holds apart
    fn requirements_for_grant(
        &self,
        held: &BTreeSet<TermId>,
        reference_number: Option<&str>,
        date_of_birth: Option<Date>,
        medicals: &[HeldMedical],
        requirements_met: &[RequirementMet],
        logbook: &Logbook,
        as_of: Date,
    ) -> Vec<RequirementsForGrant> {
        let _ = (
            held,
            reference_number,
            date_of_birth,
            medicals,
            requirements_met,
            logbook,
            as_of,
        );
        Vec::new()
    }

    /// Each requirement's result on a day.
    fn currency(&self, as_of: Date, logbook: &Logbook) -> Vec<(RequirementId, CurrencyResult)>;

    /// The authority's own totals of the entries dated in `range`.
    fn totals(&self, logbook: &Logbook, range: DateRange) -> Vec<AuthorityTotal>;

    /// The questions the authority asks for its information on `record`,
    /// an entry or an assessment. An authority with nothing to ask about a
    /// kind of record returns no questions for it.
    ///
    /// A question that is asked only of some records (only of a session,
    /// say, or only of an entry with an approach) is kept in the list, with
    /// a [`Condition`] on the record as its `applies_when`, rather than
    /// left out. Then [`Questions::retain_applicable_answers_for`]
    /// removes its answer once the record no longer meets the condition;
    /// an answer to a question left out would be kept, as no question's.
    fn questions_for(&self, record: Record) -> Questions;

    /// The fields of an entry these rules ask only on a condition, each with
    /// that condition: instructor time only of a holder of an instructor
    /// rating, say (CASR 1998 reg 61.345(3)(g)). A field given no condition
    /// is asked, so the default, none, asks every field. The host evaluates
    /// them with [`entry_field_applies`], and asks a field when any of the
    /// pilot's authorities asks it.
    ///
    /// A condition is evaluated against the entry and what the pilot held on
    /// its date ([`Condition::Holds`]). No answer is given to it, so a
    /// condition on an answer ([`Condition::Answer`],
    /// [`Condition::CountAtLeast`], [`Condition::Chosen`]) never holds here.
    ///
    /// They decide only what is asked, not what is valid: a value in a field
    /// that is not asked is still accepted and kept.
    ///
    /// What a host may rely on, which the authority keeps and nothing
    /// checks: each field is given at most once. A field given more than
    /// once is asked when any of its conditions holds.
    fn entry_fields(&self) -> Vec<(EntryField, Condition)> {
        Vec::new()
    }

    /// The problems with `information`, the authority's information on
    /// `record`, each at a question or at the information as a whole
    /// ([`ProblemAt`]): a missing or unsupported version is reported at the
    /// information as a whole. The record gives the context (an entry's
    /// capacity, say, or an assessment's aircraft, from the entry it names,
    /// given with it); the information is what is checked, and is
    /// the one passed, not the record's own.
    ///
    /// The host saves a record's information in this order: it finds the
    /// stored information ([`Record::information_for`] the authority's
    /// [`id`]) or starts new; it removes the answers to questions that do
    /// not apply ([`Questions::retain_applicable_answers_for`]); it asks for
    /// the problems with what is left, here, and for the required questions
    /// left unanswered ([`Questions::required_unanswered_for`]); and, unless a
    /// problem is a refusal, it writes the version ([`Questions::stamp`]) and
    /// saves. So the information's version is as it was stored
    /// ([`AuthoritySpecificInformation::version`]): `None` for information
    /// not saved yet.
    ///
    /// The host also asks again about each assessment that names an entry
    /// whenever that entry is changed, with the entry as it would be and the
    /// assessment's stored information, for each authority that holds
    /// information on it; it refuses the change when a problem with any of
    /// them is a refusal. It does not delete an entry that an assessment
    /// names.
    ///
    /// An authority that asks nothing about a kind of record returns no
    /// questions for it, and so reports no problem at a question.
    ///
    /// [`AuthoritySpecificInformation::version`]: crate::entry::AuthoritySpecificInformation::version
    /// [`Record::information_for`]: crate::entry::Record::information_for
    /// [`id`]: LicensingAuthority::id
    fn problems_for(
        &self,
        record: Record,
        information: &AuthoritySpecificInformation,
    ) -> Vec<Problem>;

    /// The authority's stored information on `record`, brought up to the
    /// version these rules write, from any older version they still read:
    /// `Ok(None)` when it is at that version already, so there is nothing to
    /// rewrite. `Ok(None)` says only that: it is not a check of the answers,
    /// which is [`problems_for`]'s.
    ///
    /// Only stored information is migrated. A record with no information for
    /// this authority ([`Record::information_for`] gives `None`) has nothing
    /// to migrate, and the host does not call this for it: its questions are
    /// unanswered, which is [`problems_for`]'s to report. Stored information
    /// always holds a version, as the host stamps it on saving, so stored
    /// information without one is damaged.
    ///
    /// The migrated information is stamped with the current version
    /// ([`Questions::stamp`]) and reads as current to this authority's own
    /// [`problems_for`]. Running it on what it returned gives `Ok(None)`.
    /// A migration changes only what it guesses nothing about.
    ///
    /// Information these rules cannot migrate is refused
    /// ([`MigrationRefused`]), by kind, and the host's advice follows the
    /// kind: from a newer version than these rules write ([`Newer`]), update
    /// the app; older than every migration the authority keeps
    /// ([`TooOld`]), update in steps; not readable as the version it claims
    /// ([`Unreadable`]), including stored information with no version, the
    /// record is damaged and its file needs correcting; readable as its own
    /// version but lacking an answer the new version needs, which only the
    /// pilot can give ([`NeedsAnswer`]), add the answer its message names,
    /// under that key in the stored information as it stands, which the
    /// migration reads there.
    ///
    /// The default is for an authority with no format history: it reads the
    /// version only, returning `Ok(None)` for information at the version of
    /// [`questions_for`](LicensingAuthority::questions_for) for the record's
    /// kind, and refuses any other, so an authority whose information has versions and has not
    /// implemented this refuses its older information visibly and does not
    /// pass it as current.
    ///
    /// [`problems_for`]: LicensingAuthority::problems_for
    /// [`Newer`]: MigrationRefused::Newer
    /// [`TooOld`]: MigrationRefused::TooOld
    /// [`Unreadable`]: MigrationRefused::Unreadable
    /// [`NeedsAnswer`]: MigrationRefused::NeedsAnswer
    /// [`Record::information_for`]: crate::entry::Record::information_for
    fn migrate_information(
        &self,
        record: Record,
        information: &AuthoritySpecificInformation,
    ) -> Result<Option<AuthoritySpecificInformation>, MigrationRefused> {
        let current = self.questions_for(record).version();
        match information.version() {
            Some(version) if version == current => Ok(None),
            Some(version) if version > current => Err(MigrationRefused::Newer(format!(
                "the information is of version {version}, newer than version {current}, which these rules write"
            ))),
            Some(version) => Err(MigrationRefused::TooOld(format!(
                "the information is of version {version}, which these rules have no migration from, to version {current}"
            ))),
            None => Err(MigrationRefused::Unreadable(format!(
                "the information holds no version: a JSON object with \"{}\" a whole number is expected",
                AuthoritySpecificInformation::VERSION_KEY
            ))),
        }
    }
}

/// Identifies a requirement. The authority's, and opaque: one regulation
/// can set several (a flight review for each class rating, say).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequirementId(String);

impl RequirementId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A requirement an authority checks, with everything a host shows of it in
/// the authority's words, so that the host holds no wording or grouping keyed
/// by an authority's ids or regulations. The host words only a heading for
/// each [`RequirementKind`], which is the kernel's.
///
/// Non-exhaustive, and built with [`Requirement::new`], so that a field added
/// later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Requirement {
    pub id: RequirementId,
    /// Its name, in the regulation's words.
    pub name: String,
    /// What meets it, in the authority's words: "1 night landing in the past
    /// 6 months", say.
    pub description: String,
    /// The noun its events are counted in, for a requirement met by a count
    /// of events. The authority's checks count them
    /// ([`CurrencyResult`]); the host shows a count with this noun.
    pub events: Option<EventsNoun>,
    /// The set a regulation sets it together with others in, so that the host
    /// shows the set as one check without reading the members' ids or names.
    /// Each member keeps its own name, description and events, so that the
    /// host can say which is short. Members sharing a set's `key` carry equal
    /// sets (the same name and description), which the authority keeps and
    /// nothing checks. `None`: it is set on its own.
    pub set: Option<RequirementSet>,
    /// Whether it is recent experience or a periodic assessment, which the
    /// host groups requirements under for its headings.
    pub kind: RequirementKind,
    /// The regulation that sets it.
    pub regulation: &'static str,
}

impl Requirement {
    /// A requirement with no events noun and set on its own; add those with
    /// [`with_events`](Requirement::with_events) and
    /// [`with_set`](Requirement::with_set).
    pub fn new(
        id: RequirementId,
        name: impl Into<String>,
        description: impl Into<String>,
        kind: RequirementKind,
        regulation: &'static str,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            description: description.into(),
            events: None,
            set: None,
            kind,
            regulation,
        }
    }

    /// The requirement, with its events counted in `events`.
    pub fn with_events(self, events: EventsNoun) -> Self {
        Self {
            events: Some(events),
            ..self
        }
    }

    /// The requirement, set together with the others in `set`.
    pub fn with_set(self, set: RequirementSet) -> Self {
        Self {
            set: Some(set),
            ..self
        }
    }
}

/// Identifies a privilege. The authority's, stable and opaque: it identifies
/// the privilege across calls of
/// [`privileges_for`](LicensingAuthority::privileges_for), or of
/// [`student_pilot_privileges`](LicensingAuthority::student_pilot_privileges),
/// which share no id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrivilegeId(String);

impl PrivilegeId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a licence and its ratings entitle a pilot to do in one category or
/// class of aircraft, in the authority's words, split into its parts. See
/// [`privileges_for`](LicensingAuthority::privileges_for).
///
/// Non-exhaustive, and built with [`Privilege::new`], so that a field added
/// later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Privilege {
    pub id: PrivilegeId,
    /// Its name, in the authority's words: "Day VFR" or "IFR", say. A string
    /// and not an enum, as flight rules do not make an enum that holds across
    /// authorities (night VFR is a rating in Australia, and is not one under
    /// the FAA's).
    pub name: String,
    /// The authority's term for the category or class of aircraft it is for,
    /// kept apart from `name` so that nothing splits a string to find it, and
    /// so that its id matches the privilege to the hours in that category or
    /// class.
    pub aircraft: Term,
    /// Its parts, at least one.
    pub parts: Vec<PrivilegePart>,
    /// The key the privileges that are the same privilege in different
    /// categories or classes of aircraft share, set with
    /// [`with_key`](Privilege::with_key). The authority's, and opaque, as
    /// [`RequirementSet::key`] is; a host groups by it and not by `name`,
    /// which is for display and may be reworded. `None` means the privilege is
    /// a group of its own. A key is not empty, and the privileges that share
    /// one each have a different `aircraft`.
    pub key: Option<String>,
    /// The medicals any one of which satisfies it, each by its authority and
    /// its term's id in that authority's
    /// [`medicals`](LicensingAuthority::medicals), set with
    /// [`with_medicals`](Privilege::with_medicals). Empty: none is needed.
    ///
    /// An authority's own kinds are each listed, and so is each Annex 1 class
    /// that satisfies it, not only the class Annex 1 names for the licence
    /// (`LicenceTitle::medical_assessment_classes`): whether a class 1
    /// satisfies a privilege that needs a class 2 is the authority's rule. A
    /// privilege may list another authority's medical, but a host can record
    /// one only with that authority's crate for now: see
    /// [`medical_in_force`](LicensingAuthority::medical_in_force) and
    /// [#79](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/79).
    pub medicals: Vec<(AuthorityId, TermId)>,
}

impl Privilege {
    pub fn new(
        id: PrivilegeId,
        name: impl Into<String>,
        aircraft: Term,
        parts: Vec<PrivilegePart>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            aircraft,
            parts,
            key: None,
            medicals: Vec::new(),
        }
    }

    /// The privilege, grouped with the others that share `key`: see
    /// [`key`](Privilege::key).
    pub fn with_key(self, key: impl Into<String>) -> Self {
        Self {
            key: Some(key.into()),
            ..self
        }
    }

    /// The privilege, satisfied by any one of `medicals`: see
    /// [`medicals`](Privilege::medicals).
    pub fn with_medicals(self, medicals: Vec<(AuthorityId, TermId)>) -> Self {
        Self { medicals, ..self }
    }
}

/// One part of a [`Privilege`] or of a [`StudentPilotPrivilege`]: one of the
/// ways it is exercised, "As pilot in command" or "With a passenger", say.
///
/// A part rests on all of its requirements. One that several parts rest on is
/// repeated in each, so each part's status stands alone; a privilege rests on
/// the union of its parts' lists, in order. Alternatives that meet a
/// requirement (an instrument proficiency check in place of a flight review,
/// say) are the requirement's own business, in its
/// [`currency`](LicensingAuthority::currency).
///
/// Non-exhaustive, and built with [`PrivilegePart::new`], so that a field
/// added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PrivilegePart {
    /// Its name, in the authority's words.
    pub name: String,
    /// Every requirement it rests on: all of them. In a [`Privilege`], each is
    /// one of [`requirements_for`](LicensingAuthority::requirements_for) for
    /// what is held; in a [`StudentPilotPrivilege`], each is one of its own
    /// [`requirements`](StudentPilotPrivilege::requirements). An empty list
    /// means nothing recorded lapses it.
    pub rests_on: Vec<RequirementId>,
}

impl PrivilegePart {
    pub fn new(name: impl Into<String>, rests_on: Vec<RequirementId>) -> Self {
        Self {
            name: name.into(),
            rests_on,
        }
    }
}

/// What a host shows of a set of requirements a regulation sets together, in
/// the authority's words: one check that is met when every member is.
///
/// Non-exhaustive, and built with [`RequirementSet::new`], so that a field
/// added later is not a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequirementSet {
    /// The key its members share. The authority's, and opaque.
    pub key: String,
    /// Its name: "Carrying a passenger by day in an aeroplane", say.
    pub name: String,
    /// What meets it: "At least 3 take-offs and 3 landings, by day or night,
    /// in the past 90 days", say.
    pub description: String,
}

impl RequirementSet {
    /// A set from its `key`, its `name` and its `description`, in that order.
    pub fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            description: description.into(),
        }
    }
}

/// The noun a requirement's events are counted in, in both of its forms, so
/// that no host makes a plural: "take-off" and "take-offs", say. The fields
/// are named for the plural categories they are used in (one take-off, any
/// other number of take-offs). A language with more forms would need a form
/// added, which is a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventsNoun {
    /// The form for one event.
    pub one: String,
    /// The form for any other number of events.
    pub other: String,
}

/// The kind of a requirement, which holds for every authority's: the host
/// words a heading for each kind. It groups requirements for those headings
/// and says nothing about what meets one: an assessment can meet a recent
/// experience requirement too.
///
/// Non-exhaustive, so that a kind an authority needs later is not a breaking
/// change: a host lists a kind it does not know under a heading of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequirementKind {
    /// Recent experience: what the pilot must have done in a past period to
    /// exercise a privilege (CASR 1998 reg 61.395, say).
    RecentExperience,
    /// A periodic assessment: the kernel's term for the requirements Part 61
    /// meets with a flight review or a proficiency check, named for the
    /// kernel's [`Assessment`](crate::entry::Assessment), which records one,
    /// as decided on logbook-shared-kernel#46. No regulation uses the term.
    PeriodicAssessment,
}

/// Identifies one of an authority's terms: a category or class an aircraft
/// counts as, something it requires to fly one, one of its totals, a title of licence, a rating
/// or endorsement, a type of instrument approach procedure, or a requirement
/// that the pilot records as met ([`RecordableRequirement`]). The
/// authority's, stable, and opaque: the host matches on it, never on a
/// term's name, so the authority can reword a name freely. Classification
/// and totals share it, so a total can be identified as one of the
/// authority's categories, say.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TermId(String);

impl TermId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One of an authority's terms, identified by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub id: TermId,
    /// Its name, in the authority's words, for display only.
    pub name: String,
}

/// An authority's words for the reference number it knows a pilot by: its
/// label on a field and the help under it, as decided on
/// logbook-shared-kernel#80; no regulation uses the term "reference number".
/// Nothing more is recorded: the number's format is not, because the
/// authority itself refuses a number it did not issue, when it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceNumberTerm {
    /// What the authority calls it on a field: "ARN".
    pub label: String,
    /// One or two sentences under the field: where the pilot finds it.
    pub help: String,
}

/// What an aircraft counts as under an authority's rules, and what they
/// require to fly it, in the authority's terms. The host only shows it, and may match what
/// is required against the ratings and endorsements a pilot holds to show
/// whether they are held: the checks that need it are the authority's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Classification {
    /// Its category and class (CASR 1998 regs 61.015 and 61.020, say).
    pub counts_as: Vec<Term>,
    /// The ratings and endorsements the authority requires to fly the
    /// aircraft, each met by any one of its terms: an appropriate aircraft
    /// class rating (CASR 1998 reg 61.375(3)), which for an aeroplane in the
    /// single-engine aeroplane class either the single-engine or the
    /// multi-engine aeroplane class rating is (reg 61.375(4)), or a design
    /// feature endorsement (reg 61.755), say.
    pub requires: Vec<RatingRequirement>,
    pub cautions: Vec<String>,
}

/// A rating or endorsement that an authority requires to fly an aircraft
/// ([`Classification::requires`]), met by holding any one of its terms. The
/// name, and the shape, were decided on
/// [logbook-shared-kernel#77](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/77):
/// Part 61 has no word for ratings and endorsements alone. It is not the
/// requirement an authority checks the currency of ([`Requirement`]).
///
/// A host shows one with more than one term as its terms' names joined by
/// "or" ("single-engine aeroplane class rating or multi-engine aeroplane
/// class rating"), and, where it names what is not held, names the first.
///
/// What a host may rely on, which the authority keeps and nothing checks:
/// `any_of` is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatingRequirement {
    /// The ratings and endorsements any one of which meets it, the first
    /// being the one to name when none is held.
    pub any_of: Vec<Term>,
}

/// A problem with an authority's information on a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub at: ProblemAt,
    pub kind: ProblemKind,
    pub text: String,
    pub regulation: &'static str,
}

/// What a passed flight test grants ([`LicensingAuthority::grants_from`]).
/// The ids are the authority's own, which the host matches by equality and
/// never parses.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Grant {
    /// A title of licence: Annex 1's, or the authority's own.
    LicenceTitle(LicenceTitleId),
    /// A rating or endorsement.
    RatingOrEndorsement(TermId),
}

/// A problem with what is held under a licence: a refusal, which stops the
/// licence being saved, or a warning, which the host shows. Built with
/// [`LicenceProblem::new`], so that a field may be added without breaking an
/// authority that gives these.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LicenceProblem {
    pub at: LicenceProblemAt,
    pub kind: ProblemKind,
    /// In the authority's words.
    pub text: String,
    pub regulation: &'static str,
    /// What the host's report leaves out while the problem stands, in the
    /// authority's words: the instrument proficiency check, say, when an
    /// instrument rating is held without the endorsements it needs. The host
    /// shows it with the report, and never works out for itself which problem
    /// it applies to. `None`: the problem changes nothing in the report.
    /// Several problems may carry the same note; a host shows equal notes once.
    ///
    /// What a host may rely on: when it is `Some`, it is not empty or only
    /// whitespace; the builder makes sure of this, and an authority setting
    /// the field itself keeps it.
    pub report_leaves_out: Option<String>,
}

impl LicenceProblem {
    pub fn new(
        at: LicenceProblemAt,
        kind: ProblemKind,
        text: impl Into<String>,
        regulation: &'static str,
    ) -> Self {
        Self {
            at,
            kind,
            text: text.into(),
            regulation,
            report_leaves_out: None,
        }
    }

    /// This problem, saying what the report leaves out while it stands
    /// ([`report_leaves_out`](LicenceProblem::report_leaves_out)). A method
    /// on `new`'s result, so that `new` keeps its arguments and an authority
    /// that gives no such note is unchanged. A blank note is no note: the
    /// field stays `None`.
    pub fn with_report_leaves_out(mut self, note: impl Into<String>) -> Self {
        self.report_leaves_out = Some(note.into()).filter(|n| !n.trim().is_empty());
        self
    }
}

/// A caution about what a pilot's medicals allow under the titles held, which
/// the host shows when it is given
/// ([`medical_cautions`](LicensingAuthority::medical_cautions)). Built with
/// [`MedicalCaution::new`], so that a field may be added without breaking an
/// authority that gives these.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MedicalCaution {
    /// In the authority's words.
    pub text: String,
    /// The regulation that gives it, as the authority cites it.
    pub regulation: &'static str,
}

impl MedicalCaution {
    pub fn new(text: impl Into<String>, regulation: &'static str) -> Self {
        Self {
            text: text.into(),
            regulation,
        }
    }
}

/// Where under a licence a [`LicenceProblem`] is reported, for the host to
/// show it there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LicenceProblemAt {
    /// At a title held under the licence.
    Title(LicenceTitleId),
    /// At a rating or endorsement held under it.
    RatingOrEndorsement(TermId),
    /// At the licence as a whole: something missing from it, say.
    Licence,
}

/// Where in the authority-specific information a problem is reported, for
/// the host to show it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProblemAt {
    /// At the question with this key ([`Question::key`]).
    Question(&'static str),
    /// At the information as a whole, such as a missing or unsupported
    /// version ([`AuthoritySpecificInformation::version`]). The host shows it
    /// at the top of the authority's questions.
    ///
    /// [`AuthoritySpecificInformation::version`]: crate::entry::AuthoritySpecificInformation::version
    Information,
}

/// Whether a problem stops what it is about being saved: a record (an entry
/// or an assessment) or what is held under a licence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProblemKind {
    /// The authority cannot accept it: the information contradicts itself,
    /// or its version is missing or unsupported, or what is held under a
    /// licence breaks a rule. It is not saved.
    Refusal,
    /// It says what the authority's conditions do not support. It is the
    /// pilot's claim, so it is saved, and the host shows the warning.
    Warning,
}

/// One of an authority's own totals, in a flat list in which each says the
/// total it is part of.
///
/// What a host may rely on in the list [`LicensingAuthority::totals`]
/// returns, which the authority keeps and nothing checks: each `id` is
/// unique within the list, and each `part_of` names another total in the
/// same list, which comes before it, so the totals form no cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorityTotal {
    pub id: TermId,
    /// Its name, in the authority's words, for display only.
    pub name: String,
    pub time: FlightDuration,
    /// The total it is part of: a class of CASR 1998 reg 61.020 under its
    /// category of reg 61.015, say. `None`: it is part of no other.
    pub part_of: Option<TermId>,
}
