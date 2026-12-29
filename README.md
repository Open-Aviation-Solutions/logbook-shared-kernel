# logbook-shared-kernel

A Rust library of the part of a pilot's logbook that the logbook and each
licensing authority's rules agree on. A logbook records each flight in the
terms ICAO's Annex 1 defines (flight time, instrument flight time,
instrument ground time, night, pilot-in-command, co-pilot, pilot-in-command
under supervision, dual instruction time and solo flight time), and each
authority adds to them, narrows them and checks them under its own
regulations. This crate holds the common part, and the interface through which
an authority supplies its own.

It is for developers of logbook software who want a State's rules to be
supplied to the logbook, not built into it. It is written first for the
[Open Aviation Solutions](https://github.com/Open-Aviation-Solutions) tools:
[pilot-logbook](https://github.com/Open-Aviation-Solutions/pilot-logbook) is to use
it, and [au-casa](https://github.com/Open-Aviation-Solutions/au-casa)
implements it for CASA, Australia's authority. The design is recorded in
pilot-logbook's
[ADR 0001](https://github.com/Open-Aviation-Solutions/pilot-logbook/blob/main/ADRs/0001-logbook-shared-kernel.md).

## Status

Written, and released on crates.io (its page says which version). Until `1.0`
a breaking release is a minor version, so take it by a caret range, as
[`INSTRUCTIONS.md`, "Consumers"](INSTRUCTIONS.md#consumers) sets out.

What it holds, in two modules:

- **`entry`**: the logbook's common entry, in ICAO's terms (the date, the
  aircraft or the flight simulation training device, the route, the flight
  rules, the flight time and night, the capacity in which the pilot flew,
  instrument time, approaches, each of one of ICAO's types or of a type an
  authority declares, and with or without an aerodrome, take-offs and landings, and instructor and
  examiner time, which Annex 1 does not define); an authority's own
  information on it or on an assessment, which holds the answers to the
  authority's questions, each under its question's key, and their version
  under the key `_version`, which is reserved: no question may use it; the
  neutral description of an aircraft type that an authority classifies, which
  is
  [aircraft-type-descriptions](https://github.com/Open-Aviation-Solutions/aircraft-type-descriptions)'s,
  re-exported; and the characteristics recorded for an aircraft's airframe,
  or for a session of a device, as its own copy (`Simulated`), that the description does not give (tailwheel undercarriage, float
  alighting gear and the like), each cited to the rules that use it.
- **`authority`**: the trait an authority implements, one implementation
  built once (one object) for each authority it serves (whether an entry
  counts under its rules, what an aircraft counts as and what it requires,
  the titles of licence it issues, the class ratings that go with each, and its minimum ages, its name for the reference number it knows a pilot by (CASA's ARN), with help text, the types of instrument approach procedure it declares beyond ICAO's, the medicals it issues or accepts and whether a pilot's is in force for a privilege, and the last day it is, with the rules over the titles a pilot holds, and the problems with what is held under a licence, each a refusal or a warning and what the report leaves out while it stands, the cautions about what a pilot's medicals allow, what a pilot with no licence may do as a student pilot and where they stand against each requirement for it, what a licence requires before it is granted and how far the pilot has got, which requirements the pilot records as met, with a date (an aeronautical knowledge examination or general English language proficiency, say, and never one worked out from the logbook, the medical or the date of birth), and of which kind each is, what a passed flight test would have granted,
  its requirements, those that apply to what a pilot holds, and their currency, its own totals, which of an entry's fields it asks and on what condition, the questions it asks about an entry or an assessment,
  the problems with its answers, and the migration of its stored information to the version it writes); the machinery its currency checks are
  written over; and the description of those questions, as data for the host
  to show.

What it does not hold:

- Any one State's rules. CASA's are in au-casa; ICAO's terms themselves are
  in [icao-shared-kernel](https://github.com/Open-Aviation-Solutions/icao-shared-kernel),
  which this crate depends on.
- Storage: no repositories, databases or file formats. How an entry is
  stored is the application's.
- A user interface. The description of the questions says what to ask, not
  how to show it.

## What it is not

It is not the regulations. Whether a flight meets an authority's requirements
is that authority's implementation to decide, and nothing in this crate
changes a pilot's own responsibility under their State's regulations, such as
CASA's for a personal logbook (reg 61.345).

## Other repositories

- **[icao-shared-kernel](https://github.com/Open-Aviation-Solutions/icao-shared-kernel)**:
  ICAO's terms, which the entry is made of.
- **[au-casa](https://github.com/Open-Aviation-Solutions/au-casa)**: CASA's
  rules (Part 61), and its implementation of this crate's trait.
- **[pilot-logbook](https://github.com/Open-Aviation-Solutions/pilot-logbook)**:
  the logbook, which reads entries through this crate and calls each
  authority through its trait.

## Reporting a problem, and contributing

Report a problem, or propose a change, in this repository's
[issues](https://github.com/Open-Aviation-Solutions/logbook-shared-kernel/issues).

## Development

Requires a Rust toolchain, a C linker (`build-essential` on Debian/Ubuntu),
`git`, `curl` and `tar`. The first `make check` downloads
[addlicense](https://github.com/google/addlicense)'s release binary into
`.bin/`, and checks it against the checksum pinned in the `Makefile`.

```sh
make help            # list targets
make dev             # build
make test            # run the test suite
make check           # clippy, format check, licence headers, tests
```

## Licence

[Mozilla Public License 2.0](LICENSE). Each source file carries the licence's
notice.
