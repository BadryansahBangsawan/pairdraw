//! A thrown JavaScript error's class kept apart from its message.
//!
//! A raised error is a Rust `String`: TS's driver prints `${error.name}: ${error.message}` while
//! the CLI and MCP print `error.message`. Literal errors carry the class as the usual
//! `Class: message` prefix, but a message itself may start with `TypeError: `, so a class and a
//! message that needs exact separation (a caught JS error, a runtime message) encode it with a
//! marker the boundaries decode: `MARKER byte_len : name SEP message` (an empty name is a thrown
//! value that is not an `Error`; the length keeps any character in `name`, including `SEP`, from
//! colliding with the separator).

/// The marker that starts a structured `class SEP message` error.
pub const MARKER: char = '\u{FDD1}';

/// The marker that starts a thrown value that is not an `Error`.
const UNCLASSED_MARKER: char = '\u{FDD2}';

const SEP: char = '\u{1F}';

/// A JS error with its name and message kept apart. The name may be empty (`e.name = ""`).
pub fn classed(name: &str, message: impl AsRef<str>) -> String {
    format!("{MARKER}{}:{name}{SEP}{}", name.len(), message.as_ref())
}

/// A thrown value that is not an `Error`: its string form is the whole message and it has no
/// class prefix in TS's driver text.
pub fn unclassed(message: impl AsRef<str>) -> String {
    format!("{UNCLASSED_MARKER}{}", message.as_ref())
}

/// The name and message of a structured `Error`.
pub fn split(error: &str) -> Option<(&str, &str)> {
    let rest = error.strip_prefix(MARKER)?;
    let (length, body) = rest.split_once(':')?;
    let length: usize = length.parse().ok()?;
    let (name, tail) = body.split_at_checked(length)?;
    let message = tail.strip_prefix(SEP)?;
    Some((name, message))
}

/// Whether `error` is a marker-encoded JS error or thrown value.
pub fn is_structured(error: &str) -> bool {
    error.starts_with(MARKER) || error.starts_with(UNCLASSED_MARKER)
}

/// The text TS's parity driver writes for a thrown error: `${error.name}: ${error.message}` for
/// an `Error`, `String(error)` for a thrown value.
pub fn driver_text(error: &str) -> String {
    if let Some((name, message)) = split(error) {
        return format!("{name}: {message}");
    }
    if let Some(message) = error.strip_prefix(UNCLASSED_MARKER) {
        return message.to_owned();
    }
    error.to_owned()
}

/// The error's own message, as the CLI and MCP report `error.message`, for a structured error or
/// a driver-text error (`Class: message`, any JS error class name).
pub fn message_text(error: &str) -> &str {
    if let Some((_, message)) = split(error) {
        return message;
    }
    if let Some(message) = error.strip_prefix(UNCLASSED_MARKER) {
        return message;
    }
    match error.split_once(": ") {
        Some((name, message)) if is_error_class(name) => message,
        _ => error,
    }
}

/// Whether `name` can be a JavaScript error class name: `Error`, a built-in, or a class named for
/// its error (`ReadOnlyLibraryDefinitionError`, `AggregateError`, ...). Internal driver names such
/// as `InvalidOp` and `Unported` are left whole.
fn is_error_class(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let identifier = (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    identifier
        && (matches!(
            name,
            "Error"
                | "TypeError"
                | "RangeError"
                | "SyntaxError"
                | "ReferenceError"
                | "URIError"
                | "EvalError"
        ) || name.ends_with("Error"))
}

/// The JS runtime whose built-in message a surface reports (Bun for the CLI, Node for the MCP
/// recorder and the parity drivers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JsRuntime {
    #[default]
    Node,
    Bun,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_and_message_stay_apart() {
        // A plain Error whose message begins with a class word.
        let error = classed("Error", "TypeError: bad");
        assert_eq!(driver_text(&error), "Error: TypeError: bad");
        assert_eq!(message_text(&error), "TypeError: bad");

        // A real TypeError whose message begins with a class word.
        let error = classed("TypeError", "TypeError: bad");
        assert_eq!(driver_text(&error), "TypeError: TypeError: bad");
        assert_eq!(message_text(&error), "TypeError: bad");

        // An Error whose name is empty still writes the class separator in the driver text.
        let error = classed("", "TypeError: bad");
        assert_eq!(driver_text(&error), ": TypeError: bad");
        assert_eq!(message_text(&error), "TypeError: bad");

        // A thrown value that is not an Error has no class in the driver text.
        let error = unclassed("TypeError: bad");
        assert_eq!(driver_text(&error), "TypeError: bad");
        assert_eq!(message_text(&error), "TypeError: bad");

        // A name containing the separator never shifts the message boundary.
        let error = classed("A\u{1f}B", "boom");
        assert_eq!(split(&error), Some(("A\u{1f}B", "boom")));
        assert_eq!(message_text(&error), "boom");
        let error = classed("A\u{1f}B:7", "boom\u{1f}tail");
        assert_eq!(split(&error), Some(("A\u{1f}B:7", "boom\u{1f}tail")));
        assert_eq!(message_text(&error), "boom\u{1f}tail");
    }

    #[test]
    fn legacy_driver_text_splits_its_class() {
        assert_eq!(
            message_text("ReadOnlyLibraryDefinitionError: This component belongs to library L."),
            "This component belongs to library L."
        );
        assert_eq!(message_text("TypeError: bad"), "bad");
        // A message that starts with words before its colon is not a class.
        assert_eq!(
            message_text("The font \"Inter\" could not be loaded"),
            "The font \"Inter\" could not be loaded"
        );
        assert_eq!(message_text("Unported: render"), "Unported: render");
    }
}
