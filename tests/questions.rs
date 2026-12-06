// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An authority's questions, tested with pilot-logbook's ADR 0001's two
//! cases. Each set of questions is a fixture here only: this crate holds no
//! State's rules.

mod common;

use common::{assessment, flight, flight_parts, session, session_parts};
use icao_shared_kernel::{ApproachType, Capacity, LocationIndicator};
use logbook_shared_kernel::{
    Answer, Approach, AuthorityId, AuthoritySpecificInformation, Choice, ChoiceGroup, ChoiceKind,
    ChoicesLabels, Condition, Entry, Question, Questions, Record,
};
use serde_json::{json, Value};

/// CASA's pilot in command under supervision (CASR 1998 reg 61.095), as the
/// ADR describes its information. The ADR gives the choices' labels; the
/// questions' are words of reg 61.095(2)(b) and (3)(b). No label is
/// asserted.
fn casa_picus() -> Questions {
    let picus = || {
        Some(Condition::Capacity(
            Capacity::PilotInCommandUnderSupervision,
        ))
    };
    Questions::new(
        1,
        vec![
            Question {
                key: "route",
                label: "The supervision of the person".into(),
                regulation: "61.095(1)(c)",
                answer: Answer::Choice(vec![
                    Choice {
                        value: "operator",
                        label: "The flight is conducted by an operator that has training and \
                                checking responsibilities, and the pilot in command is \
                                authorised by the operator or its Part 142 operator to \
                                conduct the supervision"
                            .into(),
                        regulation: "61.095(2)",
                        adverse: false,
                    },
                    Choice {
                        value: "instructor",
                        label: "You are supervised by a flight instructor or flight examiner"
                            .into(),
                        regulation: "61.095(3)",
                        adverse: false,
                    },
                ]),
                applies_when: picus(),
                required: true,
            },
            Question {
                key: "receiving_flight_training",
                label: "Receiving flight training".into(),
                regulation: "61.095(3)(b)",
                answer: Answer::YesNo,
                applies_when: Some(Condition::All(vec![
                    picus().unwrap(),
                    Condition::Answer {
                        key: "route",
                        is: json!("instructor"),
                    },
                ])),
                required: true,
            },
        ],
    )
    .unwrap()
}

/// EASA's pilot-in-command under supervision (FCL.010; AMC1 FCL.050),
/// written only to test the description, and not built.
fn easa_picus() -> Questions {
    Questions::new(
        1,
        vec![Question {
            key: "countersigned_by",
            label: "Countersigned by the PIC".into(),
            regulation: "AMC1 FCL.050(b)(1)(v), (b)(5)",
            answer: Answer::Person,
            applies_when: Some(Condition::Capacity(
                Capacity::PilotInCommandUnderSupervision,
            )),
            required: true,
        }],
    )
    .unwrap()
}

/// The keys of the questions that apply to an entry flown in `capacity`.
fn applicable(
    questions: &Questions,
    capacity: Capacity,
    information: Option<Value>,
) -> Vec<&'static str> {
    let entry = flight("e", capacity);
    let information = information.map(AuthoritySpecificInformation::new);
    questions
        .applicable_for(Record::Entry(&entry), information.as_ref())
        .into_iter()
        .map(|question| question.key)
        .collect()
}

const PICUS: Capacity = Capacity::PilotInCommandUnderSupervision;

#[test]
fn casas_questions_do_not_apply_to_a_pilot_in_command() {
    assert!(applicable(&casa_picus(), Capacity::PilotInCommand, None).is_empty());
}

#[test]
fn casas_questions_ask_the_route_first() {
    assert_eq!(applicable(&casa_picus(), PICUS, None), ["route"]);
}

#[test]
fn casas_questions_ask_about_flight_training_only_on_the_instructor_route() {
    assert_eq!(
        applicable(&casa_picus(), PICUS, Some(json!({"route": "instructor"}))),
        ["route", "receiving_flight_training"]
    );
    assert_eq!(
        applicable(&casa_picus(), PICUS, Some(json!({"route": "operator"}))),
        ["route"]
    );
}

#[test]
fn the_adrs_information_answers_every_question_of_casas_that_applies() {
    let information = json!({"route": "instructor", "receiving_flight_training": false});
    let questions = casa_picus();
    assert_answers_every_question_that_applies(&questions, PICUS, &information, 2);
}

/// Each question that applies, `count` of them, has an answer of its kind in
/// `information`.
fn assert_answers_every_question_that_applies(
    questions: &Questions,
    capacity: Capacity,
    information: &Value,
    count: usize,
) {
    let entry = flight("e", capacity);
    let information = AuthoritySpecificInformation::new(information.clone());
    let applicable = questions.applicable_for(Record::Entry(&entry), Some(&information));
    assert_eq!(applicable.len(), count);
    for question in applicable {
        let answer = &information.value()[question.key];
        assert!(question.answer.accepts(answer), "{}", question.key);
    }
}

#[test]
fn easas_question_applies_only_to_pilot_in_command_under_supervision() {
    for capacity in [
        Capacity::PilotInCommand,
        Capacity::CoPilot,
        Capacity::DualInstruction,
    ] {
        assert!(
            applicable(&easa_picus(), capacity, None).is_empty(),
            "{capacity:?}"
        );
    }
    assert_eq!(applicable(&easa_picus(), PICUS, None), ["countersigned_by"]);
}

#[test]
fn a_person_named_answers_easas_question() {
    let information = json!({"countersigned_by": {"name": "A. Pilot"}});
    assert_answers_every_question_that_applies(&easa_picus(), PICUS, &information, 1);
}

#[test]
fn an_answer_is_accepted_only_in_its_kinds_stored_shape() {
    let choice = Answer::Choice(vec![Choice {
        value: "one",
        label: "One".into(),
        regulation: "",
        adverse: false,
    }]);
    assert!(choice.accepts(&json!("one")));
    assert!(!choice.accepts(&json!("two")));
    assert!(Answer::YesNo.accepts(&json!(false)));
    assert!(!Answer::YesNo.accepts(&json!("false")));
    assert!(Answer::Text.accepts(&json!("Text")));
    assert!(!Answer::Text.accepts(&json!("")));
    assert!(!Answer::Text.accepts(&json!("  ")));
    assert!(!Answer::Text.accepts(&json!(1)));
    assert!(Answer::Person.accepts(&json!({"name": "A. Pilot", "licence_number": "1"})));
    for person in [
        json!("A. Pilot"),
        json!({"licence_number": "1"}),
        json!({"name": "A. Pilot", "licence_number": 1}),
        json!({"name": "A. Pilot", "signature": "A. P."}),
    ] {
        assert!(!Answer::Person.accepts(&person), "{person}");
    }
    for count in [json!(0), json!(1), json!(12)] {
        assert!(Answer::Count.accepts(&count), "{count}");
    }
    for count in [
        json!(-1),
        json!(1.5),
        json!(2.0),
        json!("2"),
        json!(true),
        json!(null),
        json!([1]),
        json!({"count": 1}),
    ] {
        assert!(!Answer::Count.accepts(&count), "{count}");
    }
}

#[test]
fn a_persons_licence_number_may_be_null() {
    assert!(Answer::Person.accepts(&json!({"name": "A. Pilot", "licence_number": null})));
}

#[test]
fn a_persons_name_may_not_be_empty() {
    for name in ["", "  "] {
        assert!(
            !Answer::Person.accepts(&json!({ "name": name })),
            "{name:?}"
        );
    }
}

/// A flight test's purposes, each with its own outcome, as au-casa#60 asks
/// for them. No label is asserted.
fn check_purposes() -> Answer {
    let choice = |value, adverse| Choice {
        value,
        label: value.into(),
        regulation: "",
        adverse,
    };
    let group = |kind, value| ChoiceGroup {
        kind: ChoiceKind {
            value: kind,
            label: kind.into(),
        },
        choices: vec![choice(value, false)],
    };
    Answer::Choices {
        groups: vec![
            group("class_rating", "multi_engine_aeroplane_class_rating"),
            group("operational_rating", "instrument_rating"),
        ],
        each: vec![choice("passed", false), choice("failed", true)],
        labels: ChoicesLabels {
            item: "purpose".into(),
            answer: "outcome".into(),
        },
    }
}

#[test]
fn several_choices_each_of_its_kind_answered_once_in_order_are_an_answer() {
    let purposes = check_purposes();
    assert!(purposes.accepts(&json!([
        {"kind": "class_rating", "value": "multi_engine_aeroplane_class_rating", "answer": "passed"},
        {"kind": "operational_rating", "value": "instrument_rating", "answer": "failed"},
    ])));
    assert!(purposes.accepts(&json!([
        {"kind": "operational_rating", "value": "instrument_rating", "answer": "passed"},
    ])));
    let rating = |kind, value, answer| json!({"kind": kind, "value": value, "answer": answer});
    let instrument = || rating("operational_rating", "instrument_rating", "passed");
    let multi_engine = || {
        rating(
            "class_rating",
            "multi_engine_aeroplane_class_rating",
            "passed",
        )
    };
    for choices in [
        json!([]),
        json!(null),
        json!("instrument_rating"),
        instrument(),
        json!([instrument(), instrument()]),
        json!([instrument(), multi_engine()]),
        json!([
            instrument(),
            rating("operational_rating", "instrument_rating", "failed")
        ]),
        json!([rating("class_rating", "instrument_rating", "passed")]),
        json!([rating("operational_rating", "night_vfr_rating", "passed")]),
        json!([rating("operational_rating", "instrument_rating", "flown")]),
        json!([{"kind": "operational_rating", "value": "instrument_rating", "answer": null}]),
        json!([{"kind": "operational_rating", "value": "instrument_rating"}]),
        json!([{"value": "instrument_rating", "answer": "passed"}]),
        json!([{
            "kind": "operational_rating",
            "value": "instrument_rating",
            "answer": "passed",
            "remarks": "",
        }]),
        json!(["instrument_rating"]),
    ] {
        assert!(!purposes.accepts(&choices), "{choices}");
    }
}

#[test]
fn an_answer_to_a_question_that_does_not_apply_meets_no_condition() {
    let question = |key, applies_when| Question {
        key,
        label: key.into(),
        regulation: "",
        answer: Answer::YesNo,
        applies_when: Some(applies_when),
        required: true,
    };
    let questions = Questions::new(
        1,
        vec![
            question("first", Condition::Capacity(Capacity::PilotInCommand)),
            question(
                "second",
                Condition::Answer {
                    key: "first",
                    is: json!(true),
                },
            ),
        ],
    )
    .unwrap();
    let information = Some(json!({"first": true}));
    assert_eq!(
        applicable(&questions, Capacity::PilotInCommand, information.clone()),
        ["first", "second"]
    );
    assert!(applicable(&questions, PICUS, information).is_empty());
}

#[test]
fn a_condition_on_a_yes_or_no_answer_matches_the_boolean_stored() {
    let questions = Questions::new(
        1,
        vec![
            Question {
                key: "first",
                label: "First".into(),
                regulation: "",
                answer: Answer::YesNo,
                applies_when: None,
                required: true,
            },
            Question {
                key: "second",
                label: "Second".into(),
                regulation: "",
                answer: Answer::Text,
                applies_when: Some(Condition::Answer {
                    key: "first",
                    is: json!(false),
                }),
                required: false,
            },
        ],
    )
    .unwrap();
    let pic = Capacity::PilotInCommand;
    assert_eq!(
        applicable(&questions, pic, Some(json!({"first": false}))),
        ["first", "second"]
    );
    for information in [json!({"first": true}), json!({"first": "false"}), json!({})] {
        assert_eq!(applicable(&questions, pic, Some(information)), ["first"]);
    }
    assert_eq!(applicable(&questions, pic, None), ["first"]);
}

#[test]
fn the_answer_to_a_follow_up_that_does_not_apply_is_removed_and_the_rest_kept() {
    let questions = casa_picus();
    let entry = flight("e", PICUS);
    let mut information = AuthoritySpecificInformation::new(json!({
        "route": "operator",
        "receiving_flight_training": false,
        "other": 1,
        "_version": 1
    }));
    questions.retain_applicable_answers_for(Record::Entry(&entry), &mut information);
    assert_eq!(
        information.value(),
        &json!({"route": "operator", "other": 1, "_version": 1})
    );
}

#[test]
fn the_required_unanswered_questions_are_those_that_apply_without_an_accepted_answer() {
    let questions = casa_picus();
    let entry = flight("e", PICUS);
    let unanswered = |information: Option<Value>| -> Vec<&'static str> {
        let information = information.map(AuthoritySpecificInformation::new);
        questions
            .required_unanswered_for(Record::Entry(&entry), information.as_ref())
            .into_iter()
            .map(|question| question.key)
            .collect()
    };
    assert_eq!(unanswered(None), ["route"]);
    assert_eq!(unanswered(Some(json!({"route": "elsewhere"}))), ["route"]);
    assert_eq!(
        unanswered(Some(json!({"route": "instructor"}))),
        ["receiving_flight_training"]
    );
    assert_eq!(
        unanswered(Some(
            json!({"route": "instructor", "receiving_flight_training": "no"})
        )),
        ["receiving_flight_training"]
    );
    assert!(unanswered(Some(json!({"route": "operator"}))).is_empty());
    assert!(unanswered(Some(
        json!({"route": "instructor", "receiving_flight_training": false})
    ))
    .is_empty());
}

#[test]
fn the_questions_version_is_stored_with_the_answers_and_read_back() {
    let questions = Questions::new(2, Vec::new()).unwrap();
    let mut information =
        AuthoritySpecificInformation::new(json!({"route": "operator", "_version": 1}));
    questions.stamp(&mut information);
    assert_eq!(
        information.value(),
        &json!({"route": "operator", "_version": 2})
    );
    assert_eq!(information.version(), Some(questions.version()));
}

#[test]
fn stamping_null_information_gives_it_only_the_version() {
    let mut information = AuthoritySpecificInformation::new(Value::Null);
    casa_picus().stamp(&mut information);
    assert_eq!(information.value(), &json!({"_version": 1}));
}

#[test]
fn information_without_a_whole_number_under_the_key_has_no_version() {
    for value in [
        json!({}),
        json!({"_version": "1"}),
        json!({"_version": 1.5}),
        json!({"_version": -1}),
        json!({"_version": u64::from(u32::MAX) + 1}),
        json!([1]),
    ] {
        assert_eq!(
            AuthoritySpecificInformation::new(value.clone()).version(),
            None,
            "{value}"
        );
    }
}

/// Questions with one that always applies, a follow-up on its answer, and one for
/// a pilot in command.
fn with_capacity_question() -> Questions {
    let question = |key, applies_when| Question {
        key,
        label: key.into(),
        regulation: "",
        answer: Answer::YesNo,
        applies_when,
        required: true,
    };
    Questions::new(
        1,
        vec![
            question("first", None),
            question(
                "second",
                Some(Condition::Answer {
                    key: "first",
                    is: json!(true),
                }),
            ),
            question("pic", Some(Condition::Capacity(Capacity::PilotInCommand))),
        ],
    )
    .unwrap()
}

#[test]
fn a_capacity_condition_holds_only_for_an_entry() {
    let questions = with_capacity_question();
    let entry = flight("e", Capacity::PilotInCommand);
    let assessment = assessment("a", &entry);
    let keys = |record| -> Vec<&'static str> {
        questions
            .applicable_for(record, None)
            .into_iter()
            .map(|question| question.key)
            .collect()
    };
    assert_eq!(keys(Record::Entry(&entry)), ["first", "pic"]);
    // Not even when the entry it names is of that capacity.
    let record = Record::Assessment {
        assessment: &assessment,
        entry: &entry,
    };
    assert_eq!(keys(record), ["first"]);
}

#[test]
fn an_assessments_answers_apply_remove_and_leave_unanswered_as_an_entrys_do() {
    let questions = with_capacity_question();
    let entry = flight("e", Capacity::PilotInCommand);
    let assessment = assessment("a", &entry);
    let record = Record::Assessment {
        assessment: &assessment,
        entry: &entry,
    };
    let keys = |questions: Vec<&Question>| -> Vec<&'static str> {
        questions.into_iter().map(|question| question.key).collect()
    };
    let mut information =
        AuthoritySpecificInformation::new(json!({"first": false, "second": true, "pic": true}));
    assert_eq!(
        keys(questions.applicable_for(record, Some(&information))),
        ["first"]
    );
    questions.retain_applicable_answers_for(record, &mut information);
    assert_eq!(information.value(), &json!({"first": false}));
    let information = AuthoritySpecificInformation::new(json!({"first": true}));
    assert_eq!(
        keys(questions.required_unanswered_for(record, Some(&information))),
        ["second"]
    );
}

#[test]
fn a_records_information_is_found_by_its_authority() {
    let authority = AuthorityId::new("XX", "TEST").unwrap();
    let other = AuthorityId::new("YY", "TEST").unwrap();
    let information = AuthoritySpecificInformation::new(json!({"first": true}));
    let mut parts = flight_parts("e", Capacity::PilotInCommand);
    parts
        .authority_information
        .insert(authority.clone(), information.clone());
    let entry = Entry::new(parts).unwrap();
    let mut assessment = assessment("a", &entry);
    assessment
        .authority_information
        .insert(authority.clone(), information.clone());
    for record in [
        Record::Entry(&entry),
        Record::Assessment {
            assessment: &assessment,
            entry: &entry,
        },
    ] {
        assert_eq!(record.information_for(&authority), Some(&information));
        assert_eq!(record.information_for(&other), None);
    }
}

/// Questions with one for a session, one for a flight, one for an entry with
/// an approach, and a follow-up to the approach question.
fn with_record_questions() -> Questions {
    let question = |key, applies_when| Question {
        key,
        label: key.into(),
        regulation: "",
        answer: Answer::YesNo,
        applies_when: Some(applies_when),
        required: false,
    };
    Questions::new(
        1,
        vec![
            question("session", Condition::Session),
            question("flight", Condition::Flight),
            question("approach", Condition::AnyApproach),
            question(
                "follow_up",
                Condition::Answer {
                    key: "approach",
                    is: json!(true),
                },
            ),
        ],
    )
    .unwrap()
}

fn an_approach() -> Approach {
    Approach::new(
        ApproachType::Ils,
        Some(LocationIndicator::parse("YSBK").unwrap()),
        false,
    )
}

#[test]
fn a_record_condition_holds_only_for_an_entry_of_its_kind_or_that_records_an_approach() {
    let questions = with_record_questions();
    let flight = flight("e", Capacity::PilotInCommand);
    let session = session("s", Capacity::PilotInCommand);
    let mut parts = flight_parts("a", Capacity::PilotInCommand);
    parts.approaches.push(an_approach());
    let approached = Entry::new(parts).unwrap();
    let assessment = assessment("x", &approached);
    let keys = |record| -> Vec<&'static str> {
        questions
            .applicable_for(record, None)
            .into_iter()
            .map(|question| question.key)
            .collect()
    };
    assert_eq!(keys(Record::Entry(&flight)), ["flight"]);
    assert_eq!(keys(Record::Entry(&session)), ["session"]);
    assert_eq!(keys(Record::Entry(&approached)), ["flight", "approach"]);
    // Not even when the entry it names meets them.
    let record = Record::Assessment {
        assessment: &assessment,
        entry: &approached,
    };
    assert!(keys(record).is_empty());
}

#[test]
fn a_sessions_answers_are_kept_while_it_records_an_approach() {
    let questions = with_record_questions();
    let mut parts = session_parts("s", Capacity::PilotInCommand);
    parts.approaches.push(an_approach());
    let session = Entry::new(parts).unwrap();
    let answers = json!({"session": true, "approach": true, "follow_up": true});
    let mut information = AuthoritySpecificInformation::new(answers.clone());
    questions.retain_applicable_answers_for(Record::Entry(&session), &mut information);
    assert_eq!(information.value(), &answers);
}

#[test]
fn an_answer_is_removed_with_its_follow_up_once_the_approach_is_removed() {
    let questions = with_record_questions();
    let mut parts = flight_parts("e", Capacity::PilotInCommand);
    parts.approaches.push(an_approach());
    let answers = json!({"approach": true, "follow_up": true});
    let mut information = AuthoritySpecificInformation::new(answers.clone());
    let approached = Entry::new(parts.clone()).unwrap();
    questions.retain_applicable_answers_for(Record::Entry(&approached), &mut information);
    assert_eq!(information.value(), &answers);

    parts.approaches.clear();
    let without = Entry::new(parts).unwrap();
    questions.retain_applicable_answers_for(Record::Entry(&without), &mut information);
    assert_eq!(information.value(), &json!({}));
}

/// Questions with a count asked of a pilot in command, and a follow-up
/// that applies when the entry records an approach or the count is at
/// least one.
fn with_count_question() -> Questions {
    Questions::new(
        1,
        vec![
            Question {
                key: "count",
                label: "count".into(),
                regulation: "",
                answer: Answer::Count,
                applies_when: Some(Condition::Capacity(Capacity::PilotInCommand)),
                required: false,
            },
            Question {
                key: "follow_up",
                label: "follow_up".into(),
                regulation: "",
                answer: Answer::YesNo,
                applies_when: Some(Condition::Any(vec![
                    Condition::AnyApproach,
                    Condition::CountAtLeast { key: "count", n: 1 },
                ])),
                required: false,
            },
        ],
    )
    .unwrap()
}

#[test]
fn a_count_condition_holds_only_on_a_count_of_at_least_n() {
    let questions = with_count_question();
    let pic = Capacity::PilotInCommand;
    for count in [json!(1), json!(2)] {
        assert_eq!(
            applicable(&questions, pic, Some(json!({ "count": count }))),
            ["count", "follow_up"],
            "{count}"
        );
    }
    for count in [json!(0), json!("1"), json!(1.0), json!(-1), json!(true)] {
        assert_eq!(
            applicable(&questions, pic, Some(json!({ "count": count }))),
            ["count"],
            "{count}"
        );
    }
    assert_eq!(applicable(&questions, pic, Some(json!({}))), ["count"]);
    assert_eq!(applicable(&questions, pic, None), ["count"]);
    assert!(applicable(&questions, PICUS, Some(json!({"count": 1}))).is_empty());
}

#[test]
fn an_any_condition_holds_when_any_of_its_conditions_does() {
    let questions = with_count_question();
    let mut parts = flight_parts("a", Capacity::PilotInCommand);
    parts.approaches.push(an_approach());
    let approached = Entry::new(parts).unwrap();
    let flight = flight("e", Capacity::PilotInCommand);
    let assessment = assessment("x", &flight);
    let keys = |record, answers: Value| -> Vec<&'static str> {
        let information = AuthoritySpecificInformation::new(answers);
        questions
            .applicable_for(record, Some(&information))
            .into_iter()
            .map(|question| question.key)
            .collect()
    };
    assert_eq!(
        keys(Record::Entry(&approached), json!({"count": 0})),
        ["count", "follow_up"]
    );
    assert_eq!(
        keys(Record::Entry(&flight), json!({"count": 1})),
        ["count", "follow_up"]
    );
    assert_eq!(keys(Record::Entry(&flight), json!({"count": 0})), ["count"]);
    assert!(keys(
        Record::Assessment {
            assessment: &assessment,
            entry: &flight
        },
        json!({"count": 1})
    )
    .is_empty());
}

/// Purposes, then a follow-up that applies when they include an instrument
/// rating, and one when they include any class rating.
fn with_chosen_questions() -> Questions {
    let follow_up = |key, kind, value: Option<&'static str>| Question {
        key,
        label: key.into(),
        regulation: "",
        answer: Answer::YesNo,
        applies_when: Some(Condition::Chosen {
            key: "purposes",
            kind,
            value,
        }),
        required: true,
    };
    Questions::new(
        1,
        vec![
            Question {
                key: "purposes",
                label: "purposes".into(),
                regulation: "",
                answer: check_purposes(),
                applies_when: None,
                required: true,
            },
            follow_up(
                "instrument",
                "operational_rating",
                Some("instrument_rating"),
            ),
            follow_up("any_class", "class_rating", None),
        ],
    )
    .unwrap()
}

#[test]
fn a_chosen_condition_holds_when_the_answer_includes_an_item_of_its_kind_and_value() {
    let questions = with_chosen_questions();
    let pic = Capacity::PilotInCommand;
    let item = |kind, value| json!({"kind": kind, "value": value, "answer": "passed"});
    let class = || item("class_rating", "multi_engine_aeroplane_class_rating");
    let instrument = || item("operational_rating", "instrument_rating");
    let keys = |purposes: Value| applicable(&questions, pic, Some(json!({ "purposes": purposes })));

    assert_eq!(keys(json!([instrument()])), ["purposes", "instrument"]);
    assert_eq!(keys(json!([class()])), ["purposes", "any_class"]);
    assert_eq!(
        keys(json!([class(), instrument()])),
        ["purposes", "instrument", "any_class"]
    );
    // Another value is not the value asked for.
    assert_eq!(
        keys(json!([item("operational_rating", "night_vfr_rating")])),
        ["purposes"]
    );
    // An answer the question refuses meets nothing: a choice it does not
    // offer, an answer not among its `each`, an item of the wrong shape.
    for refused in [
        json!([item("class_rating", "instrument_rating")]),
        json!([{"kind": "operational_rating", "value": "instrument_rating", "answer": "bogus"}]),
        json!([{"kind": "operational_rating", "value": "instrument_rating"}]),
        json!([instrument(), class()]),
        json!([instrument(), instrument()]),
    ] {
        assert_eq!(keys(refused.clone()), ["purposes"], "{refused}");
    }
    for not_met in [
        json!([]),
        json!(null),
        instrument(),
        json!("instrument_rating"),
    ] {
        assert_eq!(keys(not_met.clone()), ["purposes"], "{not_met}");
    }
    assert_eq!(applicable(&questions, pic, Some(json!({}))), ["purposes"]);
    assert_eq!(applicable(&questions, pic, None), ["purposes"]);
}

#[test]
fn an_answer_guarded_by_a_chosen_condition_is_removed_once_its_purpose_is_unchosen() {
    let questions = with_chosen_questions();
    let entry = flight("e", Capacity::PilotInCommand);
    let instrument =
        json!({"kind": "operational_rating", "value": "instrument_rating", "answer": "passed"});
    let mut information = AuthoritySpecificInformation::new(
        json!({"purposes": [instrument], "instrument": true, "any_class": true}),
    );
    questions.retain_applicable_answers_for(Record::Entry(&entry), &mut information);
    assert_eq!(
        information.value(),
        &json!({"purposes": [instrument], "instrument": true})
    );
}
