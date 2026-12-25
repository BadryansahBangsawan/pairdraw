//! The questions agents ask the person: one is shown at a time, the others wait their turn.
//!
//! [`Desk`] holds no clock and no thread. The app shows [`Desk::front`] and gives the person's
//! answer; the MCP server reads the ending for the session that asked. Every way a question can
//! end is an [`Ending`], and an agent always gets one.

use serde_json::{Value, json};

use crate::picture::check_svg;

pub const MAX_QUESTION_CHARS: usize = 500;
pub const MAX_LABEL_CHARS: usize = 80;
pub const MAX_ANSWER_CHARS: usize = 2_000;
pub const MIN_CHOICES: usize = 2;
pub const MAX_CHOICES: usize = 4;
/// Questions one agent, and all agents together, may have waiting.
pub const MAX_PER_SESSION: usize = 3;
pub const MAX_WAITING: usize = 12;
/// How long nobody may answer before the question ends by itself.
pub const DEFAULT_WAIT_MS: f64 = 300_000.0;
/// How long an ending is kept for the session that asked.
const KEEP_ENDING_MS: f64 = 600_000.0;
/// The answers kept for "You already said", over all documents.
const MAX_SAID: usize = 100;
/// The longest id of a layer or document.
const MAX_ID_BYTES: usize = 128;

/// A picture on a choice.
#[derive(Clone, Debug, PartialEq)]
pub enum Picture {
    /// A layer of the document, by id.
    Layer(String),
    /// A plain drawing that passed [`check_svg`].
    Svg(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub picture: Option<Picture>,
}

/// What an agent asks. All of its text is plain text: it is shown as it is, never as markup.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub question: String,
    pub choices: Vec<Choice>,
    pub document: Option<String>,
    /// The layer the question is about.
    pub layer: Option<String>,
}

/// What happens when nobody answers in time: the person's setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnSilence {
    Decide,
    Stop,
}

/// The person's settings for questions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub enabled: bool,
    pub wait_ms: f64,
    pub on_silence: OnSilence,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            enabled: true,
            wait_ms: DEFAULT_WAIT_MS,
            on_silence: OnSilence::Decide,
        }
    }
}

/// How a question ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ending {
    /// The person picked a choice.
    Chosen { index: usize, label: String },
    /// The person wrote their own answer.
    Said(String),
    /// The person pressed "Let it decide".
    YouDecide,
    /// Nobody answered in time.
    NoAnswer(OnSilence),
    /// The document it was about was closed.
    FileClosed,
    /// The person closed the question.
    Dismissed,
    /// Questions are switched off in Settings.
    SwitchedOff,
    /// The call was cancelled or the client went away; nobody reads this.
    Cancelled,
}

impl Ending {
    /// The tool's result. `message` tells the agent what to do now.
    pub fn to_json(&self) -> Value {
        match self {
            Ending::Chosen { index, label } => json!({
                "answer": "chosen",
                "choice": index + 1,
                "label": label,
                "message": "The person picked this choice."
            }),
            Ending::Said(text) => json!({
                "answer": "text",
                "text": text,
                "message": "The person answered in their own words."
            }),
            Ending::YouDecide => json!({
                "answer": "you_decide",
                "message": "The person leaves it to you. Pick what fits best and go on."
            }),
            Ending::NoAnswer(OnSilence::Decide) => json!({
                "answer": "no_answer",
                "then": "decide",
                "message": "Nobody answered in time. Pick what fits best and go on."
            }),
            Ending::NoAnswer(OnSilence::Stop) => json!({
                "answer": "no_answer",
                "then": "stop",
                "message": "Nobody answered in time. Stop here and tell the person what you need to know."
            }),
            Ending::FileClosed => json!({
                "answer": "file_closed",
                "message": "The document was closed. Stop working on it."
            }),
            Ending::Dismissed => json!({
                "answer": "dismissed",
                "message": "The person closed the question without an answer. Do not ask it again; pick what fits best and go on."
            }),
            Ending::SwitchedOff => json!({
                "answer": "switched_off",
                "message": "Questions are switched off in Pairdraw's Settings. Do not ask again; pick what fits best and go on."
            }),
            Ending::Cancelled => json!({
                "answer": "cancelled",
                "message": "The question was withdrawn."
            }),
        }
    }
}

/// The person's answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// The choice at this place, from 0.
    Choice(usize),
    Text(String),
    YouDecide,
    Close,
}

/// A question that waits.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub id: String,
    pub session: String,
    pub ask: Ask,
    pub asked_at: f64,
    /// When it came to the front; its time runs from there. `None` while it waits its turn.
    pub shown_at: Option<f64>,
    /// Until when somebody waits for its answer.
    attended_until: f64,
}

/// An answer the person gave, for "You already said".
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub document: Option<String>,
    pub question: String,
    pub answer: String,
}

/// What the session that asked reads.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// Still waiting, behind this many others.
    Waiting {
        ahead: usize,
    },
    Ended(Ending),
}

struct Ended {
    id: String,
    session: String,
    ending: Ending,
    at: f64,
}

/// All questions that wait, and the endings nobody has read yet.
#[derive(Default)]
pub struct Desk {
    rules: Rules,
    waiting: Vec<Question>,
    ended: Vec<Ended>,
    said: Vec<Said>,
    /// The document each session works in, for questions that do not name one.
    works_in: Vec<(String, String)>,
}

impl Desk {
    pub fn rules(&self) -> Rules {
        self.rules
    }

    /// The person changed the settings. Switching questions off ends those that wait; a new time
    /// counts for the question on screen too.
    pub fn set_rules(&mut self, rules: Rules, now: f64) {
        self.rules = rules;
        if !rules.enabled {
            self.end_where(now, Ending::SwitchedOff, |_| true);
        }
        self.tick(now);
    }

    /// The app knows which document a session works in: its questions that name none are about
    /// that one, those it asked already and those to come.
    pub fn works_in(&mut self, session: &str, document: &str) {
        self.works_in.retain(|(one, _)| one != session);
        self.works_in
            .push((session.to_owned(), document.to_owned()));
        for one in &mut self.waiting {
            if one.session == session && one.ask.document.is_none() {
                one.ask.document = Some(document.to_owned());
            }
        }
    }

    /// The question to show, if any.
    pub fn front(&self) -> Option<&Question> {
        self.waiting.first()
    }

    /// The questions behind it, in turn: "1 more from Gemini".
    pub fn behind(&self) -> &[Question] {
        self.waiting.get(1..).unwrap_or_default()
    }

    /// What the person answered before in this document, oldest first.
    pub fn said<'a>(&'a self, document: Option<&'a str>) -> impl Iterator<Item = &'a Said> {
        self.said
            .iter()
            .filter(move |said| said.document.as_deref() == document)
    }

    /// Puts a question in line under `id`, a random name the caller made. Somebody waits for the
    /// answer until `attended_until`; [`Desk::read`] moves that on. With questions switched off
    /// it ends at once.
    pub fn open(
        &mut self,
        id: &str,
        session: &str,
        ask: Ask,
        now: f64,
        attended_until: f64,
    ) -> Result<(), String> {
        let mut ask = checked(ask)?;
        if ask.document.is_none() {
            ask.document = self
                .works_in
                .iter()
                .find(|(one, _)| one == session)
                .map(|(_, document)| document.clone());
        }
        self.tick(now);
        if !self.rules.enabled {
            self.ended.push(Ended {
                id: id.to_owned(),
                session: session.to_owned(),
                ending: Ending::SwitchedOff,
                at: now,
            });
            return Ok(());
        }
        let own = self.waiting.iter().filter(|one| one.session == session);
        if own.count() >= MAX_PER_SESSION {
            return Err(format!(
                "{MAX_PER_SESSION} questions of yours already wait for an answer. Wait for those first."
            ));
        }
        if self.waiting.len() >= MAX_WAITING {
            return Err(
                "Too many questions already wait for the person. Decide yourself.".to_owned(),
            );
        }
        self.waiting.push(Question {
            id: id.to_owned(),
            session: session.to_owned(),
            ask,
            asked_at: now,
            shown_at: None,
            attended_until,
        });
        self.show_front(now);
        Ok(())
    }

    /// Reads a question of `session`. An ending is handed out once. `None` when the session has
    /// no such question: another session's looks the same as one that never was.
    pub fn read(
        &mut self,
        id: &str,
        session: &str,
        now: f64,
        attended_until: f64,
    ) -> Option<Reading> {
        self.tick(now);
        if let Some(at) = self
            .ended
            .iter()
            .position(|one| one.id == id && one.session == session)
        {
            return Some(Reading::Ended(self.ended.remove(at).ending));
        }
        let at = self
            .waiting
            .iter()
            .position(|one| one.id == id && one.session == session)?;
        let question = &mut self.waiting[at];
        question.attended_until = question.attended_until.max(attended_until);
        Some(Reading::Waiting { ahead: at })
    }

    /// The person answered question `id`. False when it is not there any more or the answer is
    /// not one it takes (an empty text, a choice it does not have).
    pub fn answer(&mut self, id: &str, reply: Reply, now: f64) -> bool {
        let Some(question) = self.waiting.iter().find(|one| one.id == id) else {
            return false;
        };
        let ending = match reply {
            Reply::Choice(index) => match question.ask.choices.get(index) {
                Some(choice) => Ending::Chosen {
                    index,
                    label: choice.label.clone(),
                },
                None => return false,
            },
            Reply::Text(text) => {
                let text: String = plain_text(&text).chars().take(MAX_ANSWER_CHARS).collect();
                if text.is_empty() {
                    return false;
                }
                Ending::Said(text)
            }
            Reply::YouDecide => Ending::YouDecide,
            Reply::Close => Ending::Dismissed,
        };
        let answer = match &ending {
            Ending::Chosen { label: text, .. } | Ending::Said(text) => Some(text.clone()),
            _ => None,
        };
        if let Some(answer) = answer {
            self.said.push(Said {
                document: question.ask.document.clone(),
                question: question.ask.question.clone(),
                answer,
            });
            if self.said.len() > MAX_SAID {
                self.said.remove(0);
            }
        }
        self.end_where(now, ending, |one| one.id == id);
        true
    }

    /// The call that asked was cancelled: the question goes and the next one gets its turn.
    pub fn cancel(&mut self, id: &str, session: &str, now: f64) {
        self.end_where(now, Ending::Cancelled, |one| {
            one.id == id && one.session == session
        });
    }

    /// A client went away with everything it asked.
    pub fn session_closed(&mut self, session: &str, now: f64) {
        self.end_where(now, Ending::Cancelled, |one| one.session == session);
        self.ended.retain(|one| one.session != session);
        self.works_in.retain(|(one, _)| one != session);
    }

    /// The person closed a document. Its answers are forgotten with it.
    pub fn file_closed(&mut self, document: &str, now: f64) {
        let about = |ask: &Option<String>| ask.as_deref() == Some(document);
        self.end_where(now, Ending::FileClosed, |one| about(&one.ask.document));
        self.said.retain(|said| !about(&said.document));
        self.works_in.retain(|(_, one)| one != document);
    }

    /// Ends what ran out of time and drops questions nobody waits for. Whether anything changed.
    pub fn tick(&mut self, now: f64) -> bool {
        let before = self.waiting.len();
        // Not attended first: a client that is gone must not turn into "nobody answered".
        self.end_where(now, Ending::Cancelled, |one| one.attended_until <= now);
        let wait = self.rules.wait_ms;
        let late = Ending::NoAnswer(self.rules.on_silence);
        self.end_where(now, late, |one| {
            one.shown_at.is_some_and(|shown| now - shown >= wait)
        });
        self.ended.retain(|one| now - one.at < KEEP_ENDING_MS);
        self.waiting.len() != before
    }

    /// How long until [`Desk::tick`] has something to do.
    pub fn next_tick(&self, now: f64) -> Option<f64> {
        let shown = self
            .front()
            .and_then(|one| one.shown_at)
            .map(|shown| shown + self.rules.wait_ms);
        self.waiting
            .iter()
            .map(|one| one.attended_until)
            .chain(shown)
            .reduce(f64::min)
            .map(|at| (at - now).max(0.0))
    }

    fn end_where(&mut self, now: f64, ending: Ending, over: impl Fn(&Question) -> bool) {
        let (over, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(over);
        self.waiting = waiting;
        let over: Vec<Question> = over;
        // Nobody reads the ending of a question that was withdrawn.
        if ending != Ending::Cancelled {
            self.ended.extend(over.into_iter().map(|one| Ended {
                id: one.id,
                session: one.session,
                ending: ending.clone(),
                at: now,
            }));
        }
        self.show_front(now);
    }

    fn show_front(&mut self, now: f64) {
        if let Some(front) = self.waiting.first_mut() {
            front.shown_at.get_or_insert(now);
        }
    }
}

const LONG_ID: &str = "An id is too long.";

/// The question as it is shown, or why it cannot be asked.
fn checked(ask: Ask) -> Result<Ask, String> {
    let question = plain_text(&ask.question);
    if question.is_empty() {
        return Err("The question is empty.".to_owned());
    }
    if question.chars().count() > MAX_QUESTION_CHARS {
        return Err(format!(
            "The question is longer than {MAX_QUESTION_CHARS} characters."
        ));
    }
    if !(MIN_CHOICES..=MAX_CHOICES).contains(&ask.choices.len()) {
        return Err(format!(
            "Give {MIN_CHOICES} to {MAX_CHOICES} choices. The person can always answer in their own words."
        ));
    }
    if [&ask.document, &ask.layer]
        .into_iter()
        .flatten()
        .any(|id| id.len() > MAX_ID_BYTES)
    {
        return Err(LONG_ID.to_owned());
    }
    let mut choices: Vec<Choice> = Vec::with_capacity(ask.choices.len());
    for choice in ask.choices {
        let label = plain_line(&choice.label);
        if label.is_empty() {
            return Err("A choice has no label.".to_owned());
        }
        if label.chars().count() > MAX_LABEL_CHARS {
            return Err(format!(
                "A choice's label is longer than {MAX_LABEL_CHARS} characters."
            ));
        }
        if choices.iter().any(|one| one.label == label) {
            return Err(format!("Two choices are called \"{label}\"."));
        }
        match &choice.picture {
            Some(Picture::Svg(svg)) => {
                check_svg(svg).map_err(|why| format!("The picture of \"{label}\": {why}."))?;
            }
            Some(Picture::Layer(id)) if id.len() > MAX_ID_BYTES => return Err(LONG_ID.to_owned()),
            _ => {}
        }
        choices.push(Choice {
            label,
            picture: choice.picture,
        });
    }
    Ok(Ask {
        question,
        choices,
        ..ask
    })
}

/// Text without what could make it look like something else: control characters and the marks
/// that turn the reading direction around. Line breaks stay.
pub fn plain_text(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter_map(|c| match c {
            '\n' => Some('\n'),
            '\t' => Some(' '),
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => None,
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    kept.trim().to_owned()
}

/// The same, on one line.
pub fn plain_line(text: &str) -> String {
    plain_text(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
