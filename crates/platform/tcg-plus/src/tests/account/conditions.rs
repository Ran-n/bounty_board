/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.628078
+ Revised: 	2026/12/20 01:12:05.645846
*/

//! What TCG+ says about entering an event, its questionnaire included.

use super::fake::{FakeApi, event, json_reply, ok, refused};
use super::{EVENT, TOKEN, account, is_layout, noticed, played};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::{
    EntryConditions, Question, QuestionKind, Questionnaire, TcgPlusAccountApi,
};
use jiff::Timestamp;
use serde_json::{Value, json};

const QUESTIONNAIRE_GOLDEN: &str = include_str!("../../../goldens/account.json");

/// A real `before_application_questionnaire` answer (event 6739627): two required radio questions.
fn real_questionnaire() -> Value {
    let golden: Value = serde_json::from_str(QUESTIONNAIRE_GOLDEN).expect("the golden is JSON");
    golden["questionnaire"]["answer"].clone()
}

#[test]
fn test_conditions_of_an_ordinary_event() {
    let api = FakeApi::new();
    api.event(event(json!({})), None);
    let found = account(&api).conditions(TOKEN, EVENT).unwrap();
    let opens = "2026-09-17T14:00:00Z".parse::<Timestamp>().unwrap();
    assert_eq!(found, EntryConditions::opening(opens));
}

/// What a test expects of the conditions read.
type Expected = fn(&EntryConditions) -> bool;

#[test]
fn test_conditions_read_each_flag() {
    let cases: [(Value, Expected); 7] = [
        (json!({"no_use_tcg_plus": true}), |c| c.at_store),
        (json!({"is_canceled": true}), |c| c.event_cancelled),
        (json!({"team_count": 3}), |c| c.team),
        (json!({"is_mynumber_auth_entry": true}), |c| {
            c.identity_check
        }),
        (
            json!({"event_application_face_recognition_setting": 1}),
            |c| c.identity_check,
        ),
        (json!({"is_appliable_by_user": false}), |c| !c.appliable),
        (json!({"apply_start_datetime": null}), |c| {
            c.opens_at.is_none()
        }),
    ];
    for (overrides, expected) in cases {
        let api = FakeApi::new();
        api.event(event(overrides.clone()), None);
        let found = account(&api).conditions(TOKEN, EVENT).unwrap();
        assert!(expected(&found), "{overrides}");
    }
}

fn item(overrides: Value) -> Value {
    let mut item = json!({"id": 7, "type": 3, "title": "Deck?", "answer_list": [], "required": false, "order": 1});
    if let (Value::Object(fields), Value::Object(changes)) = (&mut item, overrides) {
        fields.extend(changes);
    }
    item
}

#[test]
fn test_a_real_questionnaire_is_read_with_its_questions_and_intro() {
    let api = FakeApi::new();
    api.event(
        event(json!({})),
        Some(json_reply(200, &real_questionnaire())),
    );
    let found = account(&api)
        .conditions(TOKEN, EVENT)
        .unwrap()
        .questionnaire;
    let intro = "Thank your for applying for the event. Please answer a few questions.";
    assert_eq!(found, Questionnaire::new(vec![played(), noticed()], intro));
}

#[test]
fn test_each_question_type_has_its_kind_and_questions_come_in_order() {
    let api = FakeApi::new();
    let items = json!([
        item(json!({"id": 1, "type": 6, "answer_list": ["A", "B"], "order": 5, "required": true})),
        item(json!({"id": 2, "type": 2, "answer_list": ["X", "Y"], "order": 4})),
        item(json!({"id": 3, "type": 5, "order": 3})),
        item(json!({"id": 4, "type": 3, "order": 2})),
        item(json!({"id": 5, "type": 4, "answer_list": ["Yes"], "order": 1})),
    ]);
    api.event(event(json!({})), Some(ok(json!({"items": items}))));
    let found = account(&api)
        .conditions(TOKEN, EVENT)
        .unwrap()
        .questionnaire;
    let kinds: Vec<(i64, QuestionKind)> = found.questions.iter().map(|q| (q.id, q.kind)).collect();
    assert_eq!(
        kinds,
        [
            (5, QuestionKind::Single),
            (4, QuestionKind::Text),
            (3, QuestionKind::Number),
            (2, QuestionKind::Multiple),
            (1, QuestionKind::Single),
        ]
    );
    let last = Question::new(1, QuestionKind::Single, "Deck?")
        .required()
        .with_options(["A", "B"]);
    assert_eq!(found.questions.last(), Some(&last));
    assert!(!found.unsupported && found.intro.is_empty());
}

#[test]
fn test_a_question_the_app_cant_show_leaves_the_entry_to_the_site() {
    let cases = [
        (
            item(json!({"id": 9, "type": 8})),
            "question 9 has an unknown type 8",
        ),
        (
            item(json!({"id": 9, "sub_questions": [{"id": 10, "type": 3, "title": "Why?"}]})),
            "question 9 has follow-up questions",
        ),
    ];
    for (odd, said) in cases {
        let api = FakeApi::new();
        api.event(
            event(json!({})),
            Some(ok(json!({"items": [item(json!({"id": 1})), odd]}))),
        );
        let (found, logged) = logs_at(tracing::Level::WARN, || {
            account(&api)
                .conditions(TOKEN, EVENT)
                .unwrap()
                .questionnaire
        });
        let ids: Vec<i64> = found.questions.iter().map(|q| q.id).collect();
        assert!(found.unsupported && ids == [1], "{said}");
        assert!(
            logged.contains(&format!("TCG+ event {EVENT}: {said}")),
            "{logged}"
        );
    }
}

#[test]
fn test_a_question_missing_its_parts_is_a_layout_error() {
    for odd in [
        json!({"type": 3, "title": "Deck?"}),
        json!({"id": 7, "title": "Deck?"}),
        json!({"id": 7, "type": 3}),
        item(json!({"id": "seven"})),
        item(json!({"type": 4, "answer_list": []})),
        json!("Deck?"),
    ] {
        let api = FakeApi::new();
        api.event(event(json!({})), Some(ok(json!({"items": [odd]}))));
        let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
        assert!(is_layout(&error, "questionnaire"), "{odd}: {error:?}");
    }
}

#[test]
fn test_a_questionnaire_is_logged_with_its_event_and_size() {
    let api = FakeApi::new();
    api.event(
        event(json!({})),
        Some(json_reply(200, &real_questionnaire())),
    );
    let (_, logged) = logs_at(tracing::Level::INFO, || {
        account(&api).conditions(TOKEN, EVENT)
    });
    assert!(logged.contains(&format!(
        "TCG+ event {EVENT} has a questionnaire (2 questions)"
    )));
}

#[test]
fn test_an_empty_questionnaire_is_not_logged() {
    let api = FakeApi::new();
    api.event(event(json!({})), None);
    let (found, logged) = logs_at(tracing::Level::DEBUG, || {
        account(&api).conditions(TOKEN, EVENT).unwrap()
    });
    assert_eq!(found.questionnaire, Questionnaire::default());
    assert!(!logged.contains("has a questionnaire"));
}

#[test]
fn test_no_questionnaire_page_means_no_questionnaire() {
    let api = FakeApi::new();
    api.event(event(json!({})), Some(refused(404, json!({}))));
    let found = account(&api).conditions(TOKEN, EVENT).unwrap();
    assert_eq!(found.questionnaire, Questionnaire::default());
}

#[test]
fn test_a_questionnaire_that_cant_be_read_is_a_refusal_in_words() {
    let api = FakeApi::new();
    api.event(
        event(json!({})),
        Some(refused(500, json!({"alert": "serverErrorMessage"}))),
    );
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        account(&api).conditions(TOKEN, EVENT)
    });
    let Err(SourceError::Refused(refusal)) = found else {
        panic!("not a refusal: {found:?}");
    };
    assert_eq!(
        refusal.reason(super::english()),
        "TCG+ had a problem on its side. Try again in a while."
    );
    assert!(logged.contains(&format!("TCG+ questionnaire of event {EVENT} refused")));
}

#[test]
fn test_conditions_without_an_event_are_a_layout_error() {
    let api = FakeApi::new();
    api.on("GET", &format!("/user/event/{EVENT}"), ok(json!({})));
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(matches!(error, SourceError::Layout(_)));
}

#[test]
fn test_an_unreadable_opening_is_a_layout_error() {
    let api = FakeApi::new();
    api.event(event(json!({"apply_start_datetime": "soon"})), None);
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(is_layout(&error, "registration opening"), "{error:?}");
}

#[test]
fn unit_a_team_count_past_any_number_is_a_layout_error() {
    let api = FakeApi::new();
    let page = format!(
        r#"{{"success": {{"event": {{"id": {EVENT}, "team_count": Infinity, "apply_start_datetime": null}}}}}}"#
    );
    api.on(
        "GET",
        &format!("/user/event/{EVENT}"),
        bounty_board_http::testing::Reply::new(200, page),
    );
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(is_layout(&error, "team count"), "{error:?}");
}
