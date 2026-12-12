//! `Context` of esrap 2.3.13 (`src/context.js`): the command list a visitor builds. A command
//! list is shared by reference — esrap appends a child context's array and may keep pushing into
//! it afterwards (`open.indent()` after `child_context.append(open)`), so `Nested` holds an
//! `Rc<RefCell<…>>` and `Context` owns one too.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;

pub type Commands = Rc<RefCell<Vec<Command>>>;

#[derive(Clone, Debug)]
pub enum Command {
    Margin,
    Newline,
    Indent,
    Dedent,
    Space,
    Text(String),
    Nested(Commands),
}

pub struct Context<'o> {
    pub options: &'o crate::Options,
    pub language: crate::Language,
    pub commands: Commands,
    failed: Rc<RefCell<Option<String>>>,
    has_newline: bool,
    pub multiline: bool,
}

pub fn new_commands() -> Commands {
    Rc::new(RefCell::new(Vec::new()))
}

impl<'o> Context<'o> {
    pub fn new(options: &'o crate::Options) -> Self {
        Context {
            options,
            language: crate::Language::Ts,
            commands: new_commands(),
            failed: Rc::new(RefCell::new(None)),
            has_newline: false,
            multiline: false,
        }
    }

    fn push(&mut self, command: Command) {
        self.commands.borrow_mut().push(command);
    }

    pub fn indent(&mut self) {
        self.push(Command::Indent);
    }

    pub fn dedent(&mut self) {
        self.push(Command::Dedent);
    }

    pub fn margin(&mut self) {
        self.push(Command::Margin);
    }

    pub fn newline(&mut self) {
        self.has_newline = true;
        self.push(Command::Newline);
    }

    pub fn space(&mut self) {
        self.push(Command::Space);
    }

    /// `context.append(child)`: the child's list joins this one by reference.
    pub fn append(&mut self, child: Context<'_>) {
        if self.has_newline || child.multiline {
            self.multiline = true;
        }
        self.push(Command::Nested(child.commands));
    }

    pub fn write(&mut self, content: impl Into<String>, node: Option<&Value>) {
        let _ = node; // locations only reach a source map, which no caller asks for
        self.push(Command::Text(content.into()));
        if self.has_newline {
            self.multiline = true;
        }
    }

    /// `context.visit(node)`; a throw is recorded once and later visits do nothing.
    pub fn visit(&mut self, node: &Value) {
        if self.failed() {
            return;
        }
        crate::visit(self, node);
    }

    /// The first error a visitor threw, or `None`.
    pub fn fail(&self, message: String) {
        let mut failed = self.failed.borrow_mut();
        if failed.is_none() {
            *failed = Some(message);
        }
    }

    pub fn failed(&self) -> bool {
        self.failed.borrow().is_some()
    }

    pub fn error(&self) -> Option<String> {
        self.failed.borrow().clone()
    }

    pub fn empty(&self) -> bool {
        !self.commands.borrow().iter().any(has_content)
    }

    pub fn measure(&self) -> usize {
        measure(&self.commands.borrow())
    }

    pub fn new_context(&self) -> Context<'o> {
        let mut context = Context::new(self.options);
        context.language = self.language;
        context.failed = self.failed.clone();
        context
    }
}

fn measure(commands: &[Command]) -> usize {
    let mut total = 0;
    for command in commands {
        match command {
            Command::Text(text) => total += text.encode_utf16().count(),
            Command::Nested(inner) => total += measure(&inner.borrow()),
            _ => {}
        }
    }
    total
}

fn has_content(command: &Command) -> bool {
    match command {
        Command::Text(text) => !text.is_empty(),
        Command::Nested(inner) => inner.borrow().iter().any(has_content),
        _ => false,
    }
}
