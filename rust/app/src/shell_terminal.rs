//! `pairdraw shell`'s terminal editing (`commands/shell.ts`): `completeName`'s Tab completion
//! over the command and tool names, and Ctrl+C on an empty line to leave, on a half-typed one
//! to clear it. Ctrl+D ends the input; the caller writes the newline and asks to leave.

use std::rc::Rc;

use rustyline::completion::{Completer, Pair};
use rustyline::config::{BellStyle, CompletionType, Config};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{
    Cmd, ConditionalEventHandler, Context as ReadlineContext, Editor, Event, EventContext,
    EventHandler, Helper, KeyCode, KeyEvent, Modifiers, Movement, RepeatCount,
};

/// What the terminal gave the shell: a line, or the way the user asked to leave.
pub enum TerminalInput {
    Line(String),
    /// Ctrl+C on an empty line.
    Interrupted,
    /// Ctrl+D: the input ended.
    Eof,
    /// The terminal could not be read; the message the CLI prints.
    Error(String),
}

/// `completeName`: the command names (`help(`, `tools(`, ...) and the tool names, completed at
/// the start of the line only. Several hits list them; no hit lists every name.
struct ShellCompleter {
    names: Rc<Vec<String>>,
}

impl Completer for ShellCompleter {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &ReadlineContext<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let before = &line[..pos];
        let typed = before.trim_start();
        // `/\s|\(/.test(line.trimStart())`: past the name, Tab does nothing.
        if typed.chars().any(|c| c.is_whitespace() || c == '(') {
            return Ok((pos, Vec::new()));
        }
        let start = pos - typed.len();
        // Node's readline sorts the candidates it lists.
        let mut matches: Vec<&String> = self
            .names
            .iter()
            .filter(|name| name.starts_with(typed))
            .collect();
        matches.sort();
        let hits: Vec<Pair> = matches
            .iter()
            .map(|name| Pair {
                display: (*name).clone(),
                replacement: (*name).clone(),
            })
            .collect();
        if !hits.is_empty() {
            return Ok((start, hits));
        }
        Ok((
            start,
            self.names
                .iter()
                .map(|name| Pair {
                    display: name.clone(),
                    replacement: name.clone(),
                })
                .collect(),
        ))
    }
}

impl Hinter for ShellCompleter {
    type Hint = String;
}

impl Highlighter for ShellCompleter {}
impl Validator for ShellCompleter {}
impl Helper for ShellCompleter {}

/// Ctrl+C clears a half-typed line, as `clearLine` does (Ctrl+E then Ctrl+U), and interrupts an
/// empty one, which the caller turns into the leave request.
struct ClearOrInterrupt;

impl ConditionalEventHandler for ClearOrInterrupt {
    fn handle(
        &self,
        _event: &Event,
        _repeat: RepeatCount,
        _positive: bool,
        ctx: &EventContext,
    ) -> Option<Cmd> {
        if ctx.line().is_empty() {
            Some(Cmd::Interrupt)
        } else {
            Some(Cmd::Kill(Movement::WholeLine))
        }
    }
}

/// Reads one line, prompting as readline does. Every read begins with an empty line, so a
/// half-typed line left by Ctrl+C is gone.
pub fn read_line(prompt: &str, names: &Rc<Vec<String>>) -> TerminalInput {
    let config = Config::builder()
        .completion_type(CompletionType::List)
        // Node's readline does not switch bracketed paste on, and the terminal is shared with it.
        .bracketed_paste(false)
        // Node's readline writes no bell for the completions the shell offers.
        .bell_style(BellStyle::None)
        .build();
    let mut editor =
        match Editor::<ShellCompleter, DefaultHistory>::with_history(config, DefaultHistory::new())
        {
            Ok(editor) => editor,
            Err(error) => return TerminalInput::Error(error.to_string()),
        };
    editor.set_helper(Some(ShellCompleter {
        names: Rc::clone(names),
    }));
    editor.bind_sequence(
        KeyEvent(KeyCode::Char('c'), Modifiers::CTRL),
        EventHandler::Conditional(Box::new(ClearOrInterrupt)),
    );
    match editor.readline(prompt) {
        Ok(line) => TerminalInput::Line(line),
        Err(ReadlineError::Interrupted) => TerminalInput::Interrupted,
        Err(ReadlineError::Eof) => TerminalInput::Eof,
        Err(error) => TerminalInput::Error(error.to_string()),
    }
}
