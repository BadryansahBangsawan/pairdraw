//! Questions to the person: turns, every ending, limits, and who may read what.

use app_presence::picture::check_svg;
use app_presence::questions::{
    Ask, Choice, Desk, Ending, MAX_PER_SESSION, OnSilence, Picture, Reading, Reply, Rules,
};

const FAR: f64 = 1e12;

fn choice(label: &str) -> Choice {
    Choice {
        label: label.to_owned(),
        picture: None,
    }
}

fn ask(question: &str) -> Ask {
    Ask {
        question: question.to_owned(),
        choices: vec![choice("Cards"), choice("Table")],
        document: Some("doc-1".to_owned()),
        layer: Some("1:2".to_owned()),
    }
}

/// A desk with one question `q1` of session `a`, opened at 0.
fn desk() -> Desk {
    let mut desk = Desk::default();
    desk.open("q1", "a", ask("Cards or a table?"), 0.0, FAR)
        .expect("opens");
    desk
}

fn read(desk: &mut Desk, id: &str, session: &str, now: f64) -> Option<Reading> {
    desk.read(id, session, now, FAR)
}

fn ended(ending: Ending) -> Option<Reading> {
    Some(Reading::Ended(ending))
}

#[test]
fn each_answer_of_the_person_reaches_the_one_who_asked_once() {
    for (reply, ending) in [
        (
            Reply::Choice(1),
            Ending::Chosen {
                index: 1,
                label: "Table".to_owned(),
            },
        ),
        (
            Reply::Text(" Both, \u{202e}side by side ".to_owned()),
            Ending::Said("Both, side by side".to_owned()),
        ),
        (Reply::YouDecide, Ending::YouDecide),
        (Reply::Close, Ending::Dismissed),
    ] {
        let mut desk = desk();
        assert_eq!(
            read(&mut desk, "q1", "a", 5.0),
            Some(Reading::Waiting { ahead: 0 })
        );
        assert!(desk.answer("q1", reply, 10.0));
        assert!(desk.front().is_none());
        assert_eq!(read(&mut desk, "q1", "a", 20.0), ended(ending));
        assert_eq!(read(&mut desk, "q1", "a", 21.0), None);
    }
}

#[test]
fn an_answer_the_question_does_not_take_leaves_it_open() {
    let mut desk = desk();
    assert!(!desk.answer("q1", Reply::Choice(2), 1.0));
    assert!(!desk.answer("q1", Reply::Text(" \n".to_owned()), 1.0));
    assert!(!desk.answer("q9", Reply::YouDecide, 1.0));
    assert!(desk.front().is_some());
}

#[test]
fn nobody_answers_for_five_minutes_and_the_setting_says_what_then() {
    for on_silence in [OnSilence::Decide, OnSilence::Stop] {
        let mut desk = Desk::default();
        desk.set_rules(
            Rules {
                on_silence,
                ..Rules::default()
            },
            0.0,
        );
        desk.open("q1", "a", ask("Which?"), 1000.0, FAR)
            .expect("opens");
        assert_eq!(desk.next_tick(1000.0), Some(300_000.0));
        assert!(!desk.tick(300_999.0));
        assert!(desk.tick(301_000.0));
        assert_eq!(
            read(&mut desk, "q1", "a", 301_000.0),
            ended(Ending::NoAnswer(on_silence))
        );
        assert_eq!(desk.next_tick(301_000.0), None);
    }
}

#[test]
fn a_second_question_waits_its_turn_and_its_time_starts_then() {
    let mut desk = desk();
    desk.open("q2", "b", ask("Second?"), 200_000.0, FAR)
        .expect("opens");
    assert_eq!(desk.front().map(|one| one.id.as_str()), Some("q1"));
    assert_eq!(desk.behind().len(), 1);
    assert_eq!(
        read(&mut desk, "q2", "b", 200_000.0),
        Some(Reading::Waiting { ahead: 1 })
    );
    // The first one runs out; the second gets its whole five minutes.
    desk.tick(300_000.0);
    let front = desk.front().expect("the second");
    assert_eq!(
        (front.id.as_str(), front.asked_at, front.shown_at),
        ("q2", 200_000.0, Some(300_000.0))
    );
    assert!(!desk.tick(599_999.0));
    assert!(desk.tick(600_000.0));
}

#[test]
fn closing_the_file_ends_its_questions_only() {
    let mut desk = desk();
    let mut other = ask("Elsewhere?");
    other.document = Some("doc-2".to_owned());
    desk.open("q2", "a", other, 0.0, FAR).expect("opens");
    desk.file_closed("doc-1", 5.0);
    assert_eq!(read(&mut desk, "q1", "a", 6.0), ended(Ending::FileClosed));
    assert_eq!(
        read(&mut desk, "q2", "a", 6.0),
        Some(Reading::Waiting { ahead: 0 })
    );
}

#[test]
fn switching_questions_off_ends_the_open_ones_and_new_ones_at_once() {
    let mut desk = desk();
    desk.set_rules(
        Rules {
            enabled: false,
            ..Rules::default()
        },
        5.0,
    );
    assert_eq!(read(&mut desk, "q1", "a", 6.0), ended(Ending::SwitchedOff));
    desk.open("q2", "a", ask("Again?"), 7.0, FAR)
        .expect("is taken");
    assert!(desk.front().is_none());
    assert_eq!(read(&mut desk, "q2", "a", 8.0), ended(Ending::SwitchedOff));
}

#[test]
fn a_cancelled_call_or_a_client_that_left_frees_the_slot() {
    let mut desk = desk();
    desk.open("q2", "b", ask("Second?"), 0.0, FAR)
        .expect("opens");
    desk.open("q3", "c", ask("Third?"), 0.0, 60_000.0)
        .expect("opens");
    desk.cancel("q1", "b", 1.0);
    assert_eq!(
        desk.front().map(|one| one.id.as_str()),
        Some("q1"),
        "not b's to cancel"
    );
    desk.cancel("q1", "a", 1.0);
    assert_eq!(read(&mut desk, "q1", "a", 1.0), None);
    assert_eq!(desk.front().map(|one| one.id.as_str()), Some("q2"));
    desk.session_closed("b", 2.0);
    assert_eq!(desk.front().map(|one| one.id.as_str()), Some("q3"));
    // Nobody came back to wait for the third.
    assert_eq!(desk.next_tick(2.0), Some(59_998.0));
    assert!(desk.tick(60_000.0));
    assert!(desk.front().is_none());
}

#[test]
fn reading_keeps_a_question_alive() {
    let mut desk = Desk::default();
    desk.open("q1", "a", ask("Which?"), 0.0, 10_000.0)
        .expect("opens");
    assert!(desk.read("q1", "a", 9_000.0, 19_000.0).is_some());
    assert!(!desk.tick(10_000.0));
    assert!(desk.tick(19_000.0));
}

#[test]
fn a_session_reads_only_its_own_question() {
    let mut desk = desk();
    assert_eq!(read(&mut desk, "q1", "b", 1.0), None);
    desk.answer("q1", Reply::Choice(0), 2.0);
    assert_eq!(read(&mut desk, "q1", "b", 3.0), None);
    assert!(matches!(
        read(&mut desk, "q1", "a", 4.0),
        Some(Reading::Ended(_))
    ));
}

#[test]
fn an_agent_cannot_fill_the_line() {
    let mut desk = Desk::default();
    for at in 0..MAX_PER_SESSION {
        desk.open(&format!("q{at}"), "a", ask("Which?"), 0.0, FAR)
            .expect("opens");
    }
    assert!(desk.open("more", "a", ask("Which?"), 0.0, FAR).is_err());
    desk.open("other", "b", ask("Which?"), 0.0, FAR)
        .expect("another agent still may");
    for at in 0..20 {
        let _ = desk.open(
            &format!("s{at}"),
            &format!("s{at}"),
            ask("Which?"),
            0.0,
            FAR,
        );
    }
    assert_eq!(desk.behind().len() + 1, 12);
}

#[test]
fn what_cannot_be_shown_is_refused() {
    let refused = |change: &dyn Fn(&mut Ask)| {
        let mut one = ask("Which?");
        change(&mut one);
        Desk::default()
            .open("q", "a", one, 0.0, FAR)
            .expect_err("refused")
    };
    assert_eq!(
        refused(&|one| one.question = " \u{200e}".to_owned()),
        "The question is empty."
    );
    assert!(refused(&|one| one.question = "x".repeat(501)).contains("500"));
    assert!(refused(&|one| one.choices.truncate(1)).contains("2 to 4"));
    assert!(
        refused(&|one| one.choices = (0..5).map(|n| choice(&n.to_string())).collect())
            .contains("2 to 4")
    );
    assert!(refused(&|one| one.choices[0].label = "x".repeat(81)).contains("80"));
    assert!(refused(&|one| one.choices[0].label = String::new()).contains("no label"));
    assert!(refused(&|one| one.choices[1].label = "Cards\n".to_owned()).contains("Two choices"));
    let bad = Picture::Svg("<svg><script/></svg>".to_owned());
    assert!(refused(&|one| one.choices[0].picture = Some(bad.clone())).contains("<script>"));
}

#[test]
fn the_question_is_plain_text_without_marks_that_disguise_it() {
    let mut desk = Desk::default();
    let mut one = ask("<b>Which</b>\n\u{202e}one\u{7}?");
    one.choices[0].label = "A\nB".to_owned();
    desk.open("q", "a", one, 0.0, FAR).expect("opens");
    let shown = &desk.front().expect("shown").ask;
    assert_eq!(shown.question, "<b>Which</b>\none?");
    assert_eq!(shown.choices[0].label, "A B");
}

#[test]
fn what_the_person_already_said_is_kept_for_the_document() {
    let mut desk = desk();
    desk.answer("q1", Reply::Choice(0), 1.0);
    desk.open("q2", "b", ask("Colour?"), 2.0, FAR)
        .expect("opens");
    desk.answer("q2", Reply::Text("Blue".to_owned()), 3.0);
    desk.open("q3", "b", ask("Size?"), 4.0, FAR).expect("opens");
    desk.answer("q3", Reply::YouDecide, 5.0);
    let said: Vec<(&str, &str)> = desk
        .said(Some("doc-1"))
        .map(|said| (said.question.as_str(), said.answer.as_str()))
        .collect();
    assert_eq!(said, [("Cards or a table?", "Cards"), ("Colour?", "Blue")]);
    assert_eq!(desk.said(None).count(), 0);
    desk.file_closed("doc-1", 6.0);
    assert_eq!(desk.said(Some("doc-1")).count(), 0);
}

#[test]
fn a_plain_drawing_passes_and_anything_that_acts_or_reaches_out_does_not() {
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30">
      <defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/></linearGradient></defs>
      <g fill="url(#g)"><rect x="1" y='2' width="9" height="9" rx="2"/><path d="M0 0L9 9Z"></path></g>
    </svg>"##;
    assert_eq!(check_svg(drawing), Ok(()));
    let svg = |inside: &str| format!("<svg>{inside}</svg>");
    for bad in [
        String::new(),
        "hello".to_owned(),
        "<rect/>".to_owned(),
        "<svg>".to_owned(),
        "<svg/><svg/>".to_owned(),
        "<svg/>text".to_owned(),
        svg("<script>alert(1)</script>"),
        svg("<SCRIPT/>"),
        svg("<style>*{fill:url(http://x)}</style>"),
        svg("<foreignObject/>"),
        svg("<image href=\"http://x/a.png\"/>"),
        svg("<use href=\"#a\"/>"),
        svg("<text>Hi</text>"),
        svg("<rect onclick=\"x()\"/>"),
        svg("<rect onload = \"x()\"/>"),
        svg("<rect style=\"fill:red\"/>"),
        svg("<rect fill=\"url(http://x)\"/>"),
        svg("<rect fill=\"URL( 'http://x' )\"/>"),
        svg("<rect fill=\"u\\72l(x)\"/>"),
        svg("<rect fill=\"&#117;rl(x)\"/>"),
        svg("<rect fill=red />"),
        svg("<rect fill=\"red/>"),
        svg("<g></rect>"),
        svg("<!-- a -->"),
        svg("<![CDATA[x]]>"),
        svg("<svg/>"),
        "<?xml version=\"1.0\"?><svg/>".to_owned(),
        "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg/>".to_owned(),
        svg(&"<g/>".repeat(500)),
        svg(&" ".repeat(20_001)),
    ] {
        assert!(
            check_svg(&bad).is_err(),
            "let through: {}",
            &bad[..bad.len().min(80)]
        );
    }
}

#[test]
fn the_result_tells_the_agent_what_to_do() {
    let json = |ending: Ending| ending.to_json();
    let chosen = json(Ending::Chosen {
        index: 1,
        label: "Table".to_owned(),
    });
    assert_eq!(
        (
            chosen["answer"].as_str(),
            chosen["choice"].as_u64(),
            chosen["label"].as_str()
        ),
        (Some("chosen"), Some(2), Some("Table"))
    );
    assert_eq!(json(Ending::Said("Both".to_owned()))["text"], "Both");
    assert_eq!(json(Ending::NoAnswer(OnSilence::Stop))["then"], "stop");
    assert_eq!(json(Ending::NoAnswer(OnSilence::Decide))["then"], "decide");
    for (ending, answer) in [
        (Ending::YouDecide, "you_decide"),
        (Ending::FileClosed, "file_closed"),
        (Ending::Dismissed, "dismissed"),
        (Ending::SwitchedOff, "switched_off"),
    ] {
        assert_eq!(json(ending)["answer"], answer);
    }
}

#[test]
fn a_question_that_names_no_document_is_about_the_one_its_session_works_in() {
    let nowhere = || Ask {
        document: None,
        ..ask("Which?")
    };
    let mut desk = Desk::default();
    desk.open("q1", "a", nowhere(), 0.0, FAR).expect("opens");
    desk.works_in("a", "doc-7");
    desk.open("q2", "a", nowhere(), 0.0, FAR).expect("opens");
    desk.open("q3", "b", nowhere(), 0.0, FAR).expect("opens");
    let documents: Vec<Option<&str>> = desk
        .front()
        .into_iter()
        .chain(desk.behind())
        .map(|one| one.ask.document.as_deref())
        .collect();
    assert_eq!(documents, [Some("doc-7"), Some("doc-7"), None]);
}
