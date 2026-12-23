/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.751476
+ Revised: 	2026/12/23 04:18:08.646727
*/

//! The differential goldens of the write side (`scripts/goldens/b1.py` at tag `v1.0.0`): what the Python account
//! makes of questionnaires, answers, tokens, `Date` headers and refusals, and every refusal code in words in every
//! language, case for case.

use crate::TcgPlusRefusal;
use crate::account::clock::server_time;
use crate::account::questionnaire::read_questionnaire;
use crate::account::{account_id, answer_items};
use crate::refusals::{describe_in, fill};
use bounty_board_core::failures::Refusal;
use bounty_board_entries::{Answer, Question, QuestionKind, Questionnaire, Required};
use bounty_board_i18n::{LANGUAGES, Translator};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

const ACCOUNT: &str = include_str!("../../../goldens/account.json");
const REFUSALS: &str = include_str!("../../../goldens/refusals.json");
const EVENT: i64 = 6_739_627;

fn golden(text: &str) -> Value {
    serde_json::from_str(text).expect("a golden is JSON")
}

fn cases<'a>(golden: &'a Value, name: &str) -> &'a [Value] {
    let cases = golden[name]
        .as_array()
        .unwrap_or_else(|| panic!("no {name}"));
    assert!(!cases.is_empty(), "a golden without cases: {name}");
    cases
}

/// The app's words in each of its languages.
fn translator(language: &str) -> &'static Translator {
    static ALL: OnceLock<Vec<(&'static str, Translator)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        LANGUAGES
            .iter()
            .map(|(code, _)| {
                let translator = Translator::bundled();
                translator.choose(code);
                (*code, translator)
            })
            .collect()
    });
    &all.iter()
        .find(|(code, _)| *code == language)
        .expect("a language of the app")
        .1
}

const KINDS: [(QuestionKind, &str); 4] = [
    (QuestionKind::Text, "text"),
    (QuestionKind::Number, "number"),
    (QuestionKind::Single, "single"),
    (QuestionKind::Multiple, "multiple"),
];

fn kind_name(kind: QuestionKind) -> &'static str {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .expect("a kind")
        .1
}

fn question_json(question: &Question) -> Value {
    json!({
        "id": question.id,
        "kind": kind_name(question.kind),
        "title": question.title,
        "required": question.required == Required::Yes,
        "options": question.options,
    })
}

fn questionnaire_json(found: &Questionnaire) -> Value {
    json!({
        "questions": found.questions.iter().map(question_json).collect::<Vec<_>>(),
        "intro": found.intro,
        "unsupported": found.unsupported,
    })
}

/// What the Rust account makes of a questionnaire answer, as the golden writes it.
fn read(body: &Value) -> Value {
    let body: Map<String, Value> = body.as_object().cloned().unwrap_or_default();
    match read_questionnaire(EVENT, &body) {
        Ok(found) => json!({"read": questionnaire_json(&found)}),
        Err(error) => {
            json!({"error": bounty_board_core::failures::SourceError::from(error).to_string()})
        }
    }
}

fn without(case: &Value, name: &str) -> Value {
    let mut case = case.clone();
    case.as_object_mut().expect("a case").remove(name);
    case
}

#[test]
fn golden_questionnaires_read_as_python_reads_them() {
    let golden = golden(ACCOUNT);
    let real = &golden["questionnaire"];
    assert_eq!(read(&real["answer"]["success"]), without(real, "answer"));
    for case in cases(&golden, "items") {
        let item = &case["item"];
        assert_eq!(
            read(&json!({"items": [item]})),
            without(case, "item"),
            "{item}"
        );
    }
    for case in cases(&golden, "bodies") {
        assert_eq!(
            read(&case["body"]),
            without(case, "body"),
            "{}",
            case["body"]
        );
    }
}

fn question_from(value: &Value) -> Question {
    let kind = KINDS
        .iter()
        .find(|(_, name)| value["kind"] == *name)
        .expect("a kind")
        .0;
    let options: Vec<String> = serde_json::from_value(value["options"].clone()).expect("options");
    let question = Question::new(
        value["id"].as_i64().expect("an id"),
        kind,
        value["title"].as_str().expect("a title"),
    )
    .with_options(options);
    if value["required"] == true {
        question.required()
    } else {
        question
    }
}

#[test]
fn golden_answers_go_as_the_site_sends_them() {
    let golden = golden(ACCOUNT);
    for case in cases(&golden, "answers") {
        let answers: Vec<Answer> = case["answers"]
            .as_array()
            .expect("answers")
            .iter()
            .map(|a| {
                let values: Vec<String> =
                    serde_json::from_value(a["values"].clone()).expect("values");
                Answer::new(question_from(&a["question"]), values)
            })
            .collect();
        let sent: Value = serde_json::from_str(&answer_items(&answers)).expect("JSON");
        assert_eq!(sent, case["items"], "{}", case["answers"]);
    }
}

#[test]
fn golden_tokens_name_the_account_python_finds() {
    let golden = golden(ACCOUNT);
    for case in cases(&golden, "tokens") {
        let token = case["token"].as_str().expect("a token");
        assert_eq!(
            account_id(token),
            case["id"].as_str().expect("an id"),
            "{token}"
        );
    }
}

#[test]
fn golden_date_headers_read_as_python_reads_them() {
    let golden = golden(ACCOUNT);
    for case in cases(&golden, "dates") {
        let header = case["header"].as_str().expect("a header");
        let server = server_time(Some(header)).map(|clock| clock.server.as_microsecond());
        assert_eq!(
            server.map_or(Value::Null, |m| json!(m)),
            case["server"],
            "{header}"
        );
    }
}

fn pairs(value: &Value) -> Vec<(String, Value)> {
    value
        .as_array()
        .expect("pairs")
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().expect("a name").to_owned(),
                pair[1].clone(),
            )
        })
        .collect()
}

fn refusal_json(refusal: &TcgPlusRefusal) -> Value {
    let codes: Vec<Value> = refusal
        .codes()
        .into_iter()
        .map(|(code, values)| {
            let values: Vec<Value> = values.into_iter().map(|(k, v)| json!([k, v])).collect();
            json!([code, values])
        })
        .collect();
    json!({
        "fields": refusal.fields().into_iter().collect::<Vec<_>>(),
        "codes": codes,
        "no_route": refusal.no_route(),
    })
}

#[test]
fn golden_refusals_read_and_put_in_words_as_python_does() {
    let golden = golden(REFUSALS);
    for case in cases(&golden, "errors") {
        let status = u16::try_from(case["status"].as_u64().expect("a status")).expect("a status");
        let error = case["error"].as_object().cloned().expect("an error");
        let refusal = TcgPlusRefusal::new(status, error);
        let expected =
            json!({"fields": case["fields"], "codes": case["codes"], "no_route": case["no_route"]});
        assert_eq!(
            refusal_json(&refusal),
            expected,
            "{status} {}",
            case["error"]
        );
        for (language, words) in case["words"].as_object().expect("words") {
            let tr = translator(language);
            let result = refusal.result(tr);
            let found = json!({"reason": refusal.reason(tr), "outcome": result.outcome.as_str(), "detail": result.detail});
            assert_eq!(&found, words, "{language} {status} {}", case["error"]);
        }
    }
}

#[test]
fn golden_every_code_reads_in_every_language_as_python_reads_it() {
    let golden = golden(REFUSALS);
    for case in cases(&golden, "codes") {
        let code = case["code"].as_str().expect("a code");
        let values = pairs(&case["values"]);
        for (language, text) in case["texts"].as_object().expect("texts") {
            assert_eq!(
                describe_in(translator(language), code, &values),
                *text,
                "{language} {code}"
            );
        }
    }
}

#[test]
fn golden_placeholders_fill_as_python_fills_them() {
    let golden = golden(REFUSALS);
    for case in cases(&golden, "fills") {
        let text = case["text"].as_str().expect("a text");
        assert_eq!(
            fill(text, &pairs(&case["values"])),
            case["filled"],
            "{text} {}",
            case["values"]
        );
    }
}
