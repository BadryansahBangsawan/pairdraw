//! Writes what the reader finds in a profile of 0.22.5 as JSON, for `rust/parity/takeover` to compare
//! with what the app itself held.
//!
//! ```text
//! dump <webkit|chromium> <profile folder> <origin> <out folder>
//! ```
//!
//! `<out folder>/dump.json` holds the `localStorage` and the drafts and recovery copies. A binary value
//! is a file beside it, named in the JSON, so that it can be hashed.

use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use webview_storage::{Bytes, Engine, Value, local_storage, records};

/// The databases the web-based app keeps a person's work in, and their object stores.
const DATABASES: [(&str, &[&str]); 2] = [
    ("pairdraw-cloud-local", &["meta", "fig", "thumb"]),
    ("pairdraw-recovery", &["meta", "fig"]),
];

struct Out {
    folder: PathBuf,
    files: usize,
}

impl Out {
    fn value(&mut self, value: &Value) -> Result<String, Box<dyn Error>> {
        Ok(match value {
            Value::Undefined => r#"{"$undefined":true}"#.to_owned(),
            Value::Null => "null".to_owned(),
            Value::Bool(flag) => flag.to_string(),
            Value::Number(number) => number_of(*number),
            Value::String(text) => quoted(text),
            Value::Date(milliseconds) => format!(r#"{{"$date":{}}}"#, number_of(*milliseconds)),
            Value::Array(items) => {
                let mut parts = Vec::new();
                for item in items {
                    parts.push(self.value(item)?);
                }
                format!("[{}]", parts.join(","))
            }
            Value::Object(members) => {
                let mut parts = Vec::new();
                // The page's own answer drops them, as JSON does.
                for (name, member) in members.iter().filter(|(_, v)| *v != Value::Undefined) {
                    parts.push(format!("{}:{}", quoted(name), self.value(member)?));
                }
                format!("{{{}}}", parts.join(","))
            }
            Value::Map(entries) => {
                let mut parts = Vec::new();
                for (key, value) in entries {
                    parts.push(format!("[{},{}]", self.value(key)?, self.value(value)?));
                }
                format!(r#"{{"$map":[{}]}}"#, parts.join(","))
            }
            Value::Bytes(bytes) => {
                let content = match bytes {
                    Bytes::Inline(content) => content.clone(),
                    Bytes::File { path, length } => first_bytes(path, *length)?,
                };
                self.files += 1;
                let name = self.files.to_string();
                fs::write(self.folder.join(&name), &content)?;
                format!(r#"{{"$bytes":{},"file":{}}}"#, content.len(), quoted(&name))
            }
        })
    }
}

/// The `length` bytes of a value in `path`; a shorter file is an error, not a shorter value.
fn first_bytes(path: &Path, length: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut content = Vec::new();
    fs::File::open(path)?
        .take(length)
        .read_to_end(&mut content)?;
    if content.len() as u64 != length {
        return Err(format!(
            "{} holds {} bytes, not {length}",
            path.display(),
            content.len()
        )
        .into());
    }
    Ok(content)
}

fn number_of(number: f64) -> String {
    if number.is_finite() {
        number.to_string()
    } else {
        "null".to_owned()
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0}'..='\u{1f}' => out.push_str(&format!("\\u{:04x}", u32::from(character))),
            _ => out.push(character),
        }
    }
    out.push('"');
    out
}

fn error_of(error: impl std::fmt::Display) -> String {
    format!(r#"{{"$error":{}}}"#, quoted(&error.to_string()))
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [engine, root, origin, folder] = arguments.as_slice() else {
        return Err("usage: dump <webkit|chromium> <profile folder> <origin> <out folder>".into());
    };
    let engine = match engine.as_str() {
        "webkit" => Engine::WebKit,
        "chromium" => Engine::Chromium,
        other => return Err(format!("no engine {other}").into()),
    };
    let root = Path::new(root);
    let mut out = Out {
        folder: PathBuf::from(folder),
        files: 0,
    };
    fs::create_dir_all(&out.folder)?;

    let local = match local_storage(engine, root, origin) {
        Ok(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{}:{}", quoted(key), quoted(value)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Err(error) => error_of(error),
    };

    let mut databases = Vec::new();
    for (database, stores) in DATABASES {
        let mut parts = Vec::new();
        for store in stores {
            let found = match records(engine, root, origin, database, store) {
                Ok(Some(found)) => {
                    let mut rows = Vec::new();
                    for record in found {
                        let key = out.value(&record.key)?;
                        let value = match record.value {
                            Ok(value) => out.value(&value).unwrap_or_else(error_of),
                            Err(error) => error_of(error),
                        };
                        rows.push(format!(r#"{{"key":{key},"value":{value}}}"#));
                    }
                    format!("[{}]", rows.join(","))
                }
                Ok(None) => "null".to_owned(),
                Err(error) => error_of(error),
            };
            parts.push(format!("{}:{found}", quoted(store)));
        }
        databases.push(format!(
            "{}:{{\"stores\":{{{}}}}}",
            quoted(database),
            parts.join(",")
        ));
    }

    let json = format!(
        r#"{{"localStorage":{local},"databases":{{{}}}}}"#,
        databases.join(",")
    );
    fs::write(out.folder.join("dump.json"), json)?;
    println!("{} binary values", out.files);
    Ok(())
}
