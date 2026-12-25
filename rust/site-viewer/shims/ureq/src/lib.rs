//! Every request fails before it is made, so an opened file can load nothing.
use std::time::Duration;

#[derive(Debug)]
pub enum Error {
    /// The one error there is here.
    Refused,
    StatusCode(u16),
    Timeout(()),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the viewer asks the network for nothing")
    }
}

impl std::error::Error for Error {}

pub struct Agent;
pub struct Config;
pub struct Request;

impl Agent {
    pub fn config_builder() -> Config {
        Config
    }
    pub fn new_with_config(_: Config) -> Self {
        Self
    }
    pub fn get(&self, _: &str) -> Request {
        Request
    }
}

impl Config {
    pub fn timeout_global(self, _: Option<Duration>) -> Self {
        self
    }
    pub fn build(self) -> Self {
        self
    }
}

impl Request {
    pub fn header(self, _: &str, _: &str) -> Self {
        self
    }
    pub fn config(self) -> Self {
        self
    }
    pub fn timeout_global(self, _: Option<Duration>) -> Self {
        self
    }
    pub fn build(self) -> Self {
        self
    }
    pub fn call(self) -> Result<Response, Error> {
        Err(Error::Refused)
    }
}

/// An answer that never comes: `call` is the only way to one, and it always fails.
pub struct Response(Body);
pub struct Status(());
pub struct Body(());
pub struct Name(());
pub struct Value(());

impl Response {
    pub fn status(&self) -> Status {
        Status(())
    }
    pub fn headers(&self) -> Vec<(Name, Value)> {
        Vec::new()
    }
    pub fn body_mut(&mut self) -> &mut Body {
        &mut self.0
    }
}

impl Status {
    pub fn as_u16(&self) -> u16 {
        0
    }
}

impl Body {
    pub fn read_to_vec(&mut self) -> Result<Vec<u8>, Error> {
        Err(Error::Refused)
    }
}

impl Name {
    pub fn as_str(&self) -> &str {
        ""
    }
}

impl Value {
    pub fn to_str(&self) -> Result<&str, Error> {
        Err(Error::Refused)
    }
}
