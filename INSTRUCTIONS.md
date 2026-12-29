# logbook-shared-kernel — Working Instructions

The logbook's shared kernel, in Rust: the part of a pilot's logbook that
[pilot-logbook](https://github.com/Open-Aviation-Solutions/pilot-logbook) and
each licensing authority's rules (CASA's, in
[au-casa](https://github.com/Open-Aviation-Solutions/au-casa)) agree on. It is
decided in pilot-logbook's
[ADR 0001](https://github.com/Open-Aviation-Solutions/pilot-logbook/blob/main/ADRs/0001-logbook-shared-kernel.md);
read it before changing what the crate holds.

## Purpose and scope

The crate holds, in one crate and two modules (split only if something
wants the records without the interface):

- **`entry`**: the logbook's common entry, the pilot's claim in ICAO's terms
  (taken from `icao-shared-kernel`), with instructor and examiner time, which
  Annex 1 does not define but the authorities that ask for them name alike
  (decided on
  [#65](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/65)),
  and approaches whose type is ICAO's or one an authority declares
  (`ApproachProcedure`) and whose aerodrome is optional (decided on
  [#81](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/81));
  an authority's information on it or on
  an assessment (`AuthoritySpecificInformation`), stored as the authority
  gives it, holding the answers to its questions under each question's key
  (which `Questions` reads to decide which questions apply), and the questions'
  version under the reserved key `_version`
  (`AuthoritySpecificInformation::VERSION_KEY`), which no question may use;
  the neutral description of an aircraft type; and the characteristics of
  an aircraft's airframe (`AircraftCharacteristic`): the physical facts that
  any authority's rules may use and that the description does not give, as
  recorded for the aircraft, or for a session of a device (`Simulated`: the
  configuration the device represented, kept as the session's own copy, not
  linked to an aircraft); nothing implies them. A fact the description
  gives stays in the description, and a characteristic is added only when
  an authority needs it.
- **`authority`**: the trait an authority implements to supply its rules,
  one object for each authority (`LicensingAuthority::id`); the ids an
  authority gives its terms (`TermId`), shared by its classification of an
  aircraft and its totals, so that the host matches on an id and never on a
  name; the titles of licence it issues (`LicenceTitleTerm`: Annex 1's under
  its own term, or its own with a minimum age), the ratings and endorsements it
  issues (`ratings_and_endorsements`, each a `Term`), what it requires of
  them to fly an aircraft (`Classification::requires`, each a
  `RatingRequirement`, met by holding any one of its terms; decided on
  [#77](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/77)),
  the class ratings that go with one title of licence (`class_ratings_for`, by
  their ids: those its holder can be granted, not those required; none by
  default),
  its name for the reference
  number it knows a pilot by, with help text (`reference_number`, optional,
  a `ReferenceNumberTerm`), the types of instrument approach procedure it
  declares beyond ICAO's (`approach_types`, each a `Term`, none by default),
  the minimum ages it sets
  for Annex 1's (`minimum_ages`), the medicals it issues or accepts
  (`medicals`, each a `MedicalTerm`: an Annex 1 class of Medical Assessment
  under its own term, or one of its own, with the dates its document gives
  and, for one that allows a privilege only within limits, those limits as
  text; "medical" is the kernel's own word, decided on
  [#67](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/67)),
  a medical a pilot holds (`HeldMedical`, which names its authority and not
  a licence) and whether it is in force for a privilege on a day
  (`medical_in_force`), with the last day it is (`medical_last_day_in_force`,
  an `Expiry`, which must agree with it), the own titles held under a licence
  (`HeldLicenceTitle`; Annex 1's are the kernel's `Licence::titles`) and the
  rules over a licence's titles that hold for any authority
  (`licence_title_problems`); the problems with what is held under a licence,
  each a refusal or a warning, and what the report leaves out while it
  stands (`licence_problems`, `LicenceProblem::report_leaves_out`; the
  authority's own, none by default); the cautions about what a pilot's
  medicals allow under the titles held (`medical_cautions`, each a
  `MedicalCaution`; none by default); what a passed flight test would have granted (`grants_from`,
  as `Grant`s, none by default); the requirements that apply to the titles,
  ratings and endorsements a pilot holds, by their ids (`requirements_for`;
  which requirement applies to what is the authority's own rule); the
  privileges a licence and its ratings carry, each in parts that rest on
  requirements and with the medicals any one of which satisfies it
  (`privileges_for`; the host works out their status from `currency`,
  `medical_in_force` and `medical_last_day_in_force`); what a pilot with no
  pilot licence may do as a student pilot (`student_pilot_privileges`, each a `StudentPilotPrivilege` with
  requirements of its own, whose results the authority works out, and a text
  for what the records cannot show; none by default; decided on
  [#92](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/92)); what
  a licence requires before it is granted, and how far the pilot has got
  (`requirements_for_grant`, each a `RequirementsForGrant`, with the same kinds
  of `RequirementResult` and a text for what the records cannot show, which
  names every requirement for grant that has no result; none by default;
  the host gives it what the pilot holds, and the authority decides what to
  leave out for that), and
  the requirements that the pilot records as met, with a date
  (`recordable_requirements`, each a `RecordableRequirement`, none by default):
  an aeronautical knowledge examination passed or general English language
  proficiency, say, which its `RecordableRequirementKind` tells apart for the
  host to word; one that the pilot has recorded is a `RequirementMet`, dated
  the day the whole requirement was met, which a host stores as an object, with
  no kind, so that a field can be added (those worked out from the logbook, the
  medical or the date of birth, such as hours and age, are never among them, and
  a demonstration of skill, a flight test, is an `Assessment` on its flight;
  "requirement met" and "recordable" are the kernel's own words; decided on
  [#94](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/94)); the
  accumulator and check traits, the event window and `CurrencyResult` (with
  its `Expiry`: on a date, or never), so each authority writes its currency
  checks over the same machinery; the fields of the entry it asks only on a
  condition (`entry_fields`, each an `EntryField` with a `Condition`, which
  `entry_field_applies` evaluates against the entry and what the pilot held
  on its date); and the description of its questions
  (`Questions`), in which an authority asks about an entry or an assessment
  (a `Record`) as data, with no dependence on a user interface.

The neutral description of an aircraft type is `aircraft-type-descriptions`'s
`AircraftDescription`, re-exported from `entry`; this crate defines none of
its own. The plan the crate was written from, and the owner's decisions on
it, are on [#1](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/1).

Out of scope (do not add here): any one State's rules, names or regulations
(CASA's are au-casa's), ICAO's terms themselves (`icao-shared-kernel`'s),
storage and stored formats (the application's; the exceptions are the
reserved key the version of an authority's information is stored under,
which is this crate's, as
[#14](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/14)
settled, and the migration of an authority's information to the version
it writes, `LicensingAuthority::migrate_information`, so the host asks every
authority the same way), and any user interface.

The aircraft's characteristics are not one State's rules, even where only
one State's rules use a characteristic so far. The kernel records the
physical characteristics of an airframe that any authority may use, each
named in the words of a regulation that uses it and citing the rules that
do; what an authority requires for them is the authority's own, given
through `classify`. So a characteristic only CASA's rules use yet (ski
landing gear, say) is in scope, and CASA's design feature endorsement for it
is not.

## Conventions

- **Discuss before implementing** non-trivial design changes.
- **Regulatory terms only**: names and terminology must be verifiable against
  ICAO's Annex 1 for the common entry (for a field Annex 1 does not define,
  such as instructor time, against the regulations of the authorities that ask
  for it, in the noun they share), and against the regulation an example or
  test quotes. A name that no regulation uses is not introduced, unless the
  owner settles it on an issue, which the doc comment then cites: "medical",
  the kernel's word for every kind of evidence of medical fitness, and the
  dates a medical's document gives (`MedicalDate`'s `Signing` and
  `Declaration` among them) were settled on
  [#67](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/67),
  and `Renewal`, CASA EX01/24's own "renewal date", was added on
  [#97](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues/97).
- **Cite only what has been read.** A citation in a doc comment is checked
  against the rule's own text, not a summary of it, and one that cannot be
  checked is left out. Where the texts are:
  - CASA: Part 61 of CASR 1998, in pilot-logbook's `docs/part61/`
    (`part61-legislation.md`). Its exemption instruments are on the Federal
    Register of Legislation (legislation.gov.au): EX01/24, for the class 5
    medical self-declaration, is F2024L00136, and is repealed at the end of
    8 February 2027.
  - FAA: 14 CFR on eCFR (ecfr.gov, which also has an API), e.g. 61.1(b)'s
    definitions and 61.31's additional training.
  - EASA: the Easy Access Rules for Aircrew (Part-FCL) on easa.europa.eu, a
    PDF with the AMC and GM, e.g. GM1 FCL.700's table (a) of class ratings and
    their differences training.
- **The MPL notice heads each file** in `src/`, `tests/`, the `Makefile`,
  `Cargo.toml` and the workflows (the licence's Exhibit A, in that file's
  comment syntax); `addlicense -l mpl <file>` adds it. `make license-check`,
  part of `make check`, runs `addlicense -check` over the tracked files, which
  fails on a Rust, TOML or YAML file with no licence header, though it does not
  check that the header is the MPL's wording. It does not check the
  `Makefile`, which it does not recognise.
- **Module layout** is `icao-shared-kernel`'s: a module file (`entry.rs`,
  `authority.rs`) with a sibling directory of the same name holding its
  parts, and `lib.rs` re-exporting the public types so the API is flat.
- **An entry holds its rules**: `Entry` is built only through `Entry::new`,
  which answers every rule its parts break. The rules are the common part's
  own (ADR 0001's, and those agreed on #1); a rule of one State's, or of how
  the app records names, stays out.
- **No serde derives**: the stored spelling of an entry is the app's, and
  authority-specific information is stored as the authority gives it. The
  re-exported `ApproachType` and `RnpApchMinima` carry `icao-shared-kernel`'s
  serde derives, but a host maps their spelling itself and does not store
  through them.

## Dependencies

`icao-shared-kernel` and `aircraft-type-descriptions` are taken by a caret
range, for the same reason consumers take this crate by one (below). Before
starting work, check whether either has a newer release (`cargo search
icao-shared-kernel --limit 1`, and the same for aircraft-type-descriptions). A
newer patch is taken up with `cargo update -p <crate>` in the same pull
request. A newer minor version is breaking, and is taken up in the same pull
request too, which bumps this crate's minor version with it (below).
When moving to a new kernel minor, check its new exports for rules this crate
copies, and for names that clash with this crate's re-exports.

## Consumers

`pilot-logbook` is to depend on this crate (pilot-logbook#166), and `au-casa`
to implement its trait (au-casa#29).

Choose the best API, not the compatible one: while the crate is on `0.x`, a
breaking change is fine, landed with a matching PR in each consumer.

While on `0.x`, a breaking release bumps the minor version (`0.2.0`), and a
compatible one the patch. Breaking includes a change to the API and any change
that could alter what a consumer derives from the crate. A new trait method
with a default that leaves existing implementations and what consumers derive
as they were is compatible, so a patch (as 0.9.2 was, and 0.23.1 is).
Consumers take the crate by a caret range (`^0.1.0`), not pinned exactly, so
that a build with several of them (au-casa, its sibling country crates and a
logbook using them) has one copy of the crate and its types are the same in
each; a cargo update then takes up patches but not a breaking release, which
each consumer moves to in a pull request of its own (decided on
[au-casa#24](https://github.com/Open-Aviation-Solutions/au-casa/issues/24)).

## Releasing

Bump `version` in `Cargo.toml` in a pull request, and merge it: that is the
release. On each push to `main`, the Release workflow
(`.github/workflows/release.yml`) asks crates.io whether `Cargo.toml`'s version
is there yet. When it is not, it runs `make check`, publishes it through trusted
publishing (no crates.io token is kept in the repository), and tags the commit
`v<version>`. Don't push version tags by hand: nothing runs on them.

Only `main` can release. The publishing job runs in the `release` environment,
which GitHub allows only on `main`, and crates.io's trusted publisher accepts
only that environment; `main` changes only through a pull request with CI
passing.

### Setting it up

crates.io offers trusted publishing only for a crate that already exists, so
the first release is a person's, in this order:

1. **Publish the first version by hand**: `cargo publish` from `main`, once the
   crate itself is written, so that the first version is the real `0.1.0` and
   not a placeholder. Then tag the published commit on `main` by hand, since
   the workflow tags only a version it publishes itself:
   `git tag v0.1.0 <commit> && git push origin v0.1.0` (a lightweight tag, as
   the workflow makes, and as au-casa's `v0.1.0` is).
2. **Set up GitHub**: create the `release` environment with a deployment rule
   allowing only the branch `main`, and protect `main` as
   `icao-shared-kernel`'s is: a pull request, the `check` status required,
   admins included.
3. **Register the trusted publisher on crates.io**: the crate's Settings →
   Trusted Publishing, owner `Open-Aviation-Solutions`, repository
   `logbook-shared-kernel`, workflow `release.yml`, environment `release`.

Until steps 1 and 3 are done, the Release run goes red on each push to `main`:
it sees the version missing from crates.io and tries, and the
trusted-publishing exchange fails, so nothing is published. Until step 2 is
done, GitHub creates the `release` environment with no rule on it.

## Commands

`make help` lists the targets; `make check` (lint with `cargo clippy
--all-targets -- -D warnings`, format check, licence headers, tests) is what CI
and the Release workflow run.
