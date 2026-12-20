//! GPUI Kit keystroke spelling to Slint key events (`SCHEMA.md`, "Keys").
//!
//! Slint's key events carry one Unicode character: letters and punctuation are themselves, and
//! named keys and modifiers are the private code points of `i_slint_core::input::key_codes`
//! (`Key::UpArrow`, `Key::Shift`, `Key::Meta`, ...). A key step presses its modifier keys, then
//! the key, then releases everything in reverse.

/// One modifier held by a `key` step or a pointer step, in the flow vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    /// ⌘ on macOS, Ctrl elsewhere.
    Secondary,
    Ctrl,
    Shift,
    Alt,
    /// Held during a drag: the space-drag pan.
    Space,
}

impl Modifier {
    pub fn parse(name: &str) -> Option<Modifier> {
        match name {
            "secondary" => Some(Modifier::Secondary),
            "ctrl" | "control" => Some(Modifier::Ctrl),
            "shift" => Some(Modifier::Shift),
            "alt" => Some(Modifier::Alt),
            "space" => Some(Modifier::Space),
            _ => None,
        }
    }
}

/// Slint's code point for each special key (`i_slint_common::key_codes`).
mod codes {
    pub const SHIFT: char = '\u{0010}';
    pub const CONTROL: char = '\u{0011}';
    pub const ALT: char = '\u{0012}';
    pub const META: char = '\u{0017}';
    pub const BACKSPACE: char = '\u{0008}';
    pub const TAB: char = '\u{0009}';
    pub const RETURN: char = '\u{000a}';
    pub const ESCAPE: char = '\u{001b}';
    pub const DELETE: char = '\u{007f}';
    pub const SPACE: char = ' ';
    pub const UP: char = '\u{F700}';
    pub const DOWN: char = '\u{F701}';
    pub const LEFT: char = '\u{F702}';
    pub const RIGHT: char = '\u{F703}';
    pub const INSERT: char = '\u{F727}';
    pub const HOME: char = '\u{F729}';
    pub const END: char = '\u{F72B}';
    pub const PAGE_UP: char = '\u{F72C}';
    pub const PAGE_DOWN: char = '\u{F72D}';
}

/// A parsed `key` step: modifiers pressed first, then the key character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    modifiers: Vec<Modifier>,
    key: char,
}

impl KeyChord {
    /// Parses the GPUI Kit spelling (`secondary-shift-z`, `shift-down`, `plus`, ...).
    pub fn parse(spelling: &str) -> Result<KeyChord, String> {
        let parts: Vec<&str> = spelling.split('-').collect();
        let mut modifiers: Vec<Modifier> = Vec::new();
        let mut key: Option<char> = None;
        for (index, part) in parts.iter().enumerate() {
            let last = index + 1 == parts.len();
            if part.is_empty() {
                // A trailing empty segment names the minus key, as in `secondary--`.
                key = Some('-');
                continue;
            }
            if !last
                && let Some(modifier) = Modifier::parse(part)
                && modifier != Modifier::Space
            {
                if !modifiers.contains(&modifier) {
                    modifiers.push(modifier);
                }
                continue;
            }
            if !last {
                return Err(format!(
                    "unknown key modifier or key in \"{spelling}\": \"{part}\""
                ));
            }
            key = Some(translate_key(part, spelling, &mut modifiers)?);
        }
        let key = key.ok_or_else(|| format!("no key in \"{spelling}\""))?;
        if modifiers.contains(&Modifier::Secondary) && modifiers.contains(&Modifier::Ctrl) {
            return Err(format!("\"{spelling}\" names both secondary and ctrl"));
        }
        Ok(KeyChord { modifiers, key })
    }

    pub fn key(&self) -> char {
        self.key
    }

    pub fn modifiers(&self) -> &[Modifier] {
        &self.modifiers
    }

    /// Slint key code points to press before the key, in the order they are released back.
    pub fn modifier_codes(&self) -> Vec<char> {
        self.modifiers
            .iter()
            .filter_map(|modifier| modifier_code(*modifier))
            .collect()
    }
}

fn translate_key(
    part: &str,
    spelling: &str,
    modifiers: &mut Vec<Modifier>,
) -> Result<char, String> {
    if part == "plus" {
        if !modifiers.contains(&Modifier::Shift) {
            modifiers.push(Modifier::Shift);
        }
        return Ok('=');
    }
    if part.len() == 1 && part.as_bytes()[0].is_ascii_alphanumeric() {
        return part
            .chars()
            .next()
            .ok_or_else(|| format!("no key in \"{spelling}\""));
    }
    let translated = match part {
        "space" => codes::SPACE,
        "escape" => codes::ESCAPE,
        "enter" | "return" => codes::RETURN,
        "tab" => codes::TAB,
        "backspace" => codes::BACKSPACE,
        "delete" => codes::DELETE,
        "insert" => codes::INSERT,
        "home" => codes::HOME,
        "end" => codes::END,
        "pageup" => codes::PAGE_UP,
        "pagedown" => codes::PAGE_DOWN,
        "up" => codes::UP,
        "down" => codes::DOWN,
        "left" => codes::LEFT,
        "right" => codes::RIGHT,
        "equal" => '=',
        "minus" => '-',
        "comma" => ',',
        "period" => '.',
        "slash" => '/',
        "backslash" => '\\',
        "bracketleft" => '[',
        "bracketright" => ']',
        "semicolon" => ';',
        "quote" => '\'',
        "grave" => '`',
        other => return Err(format!("unknown key \"{other}\" in \"{spelling}\"")),
    };
    Ok(translated)
}

/// The Slint key code for a held modifier. Slint names ⌘ `Control` and ⌃ `Meta` on macOS (its
/// winit backend swaps them, as Qt does), so `secondary` (⌘ on macOS, Ctrl elsewhere) is always
/// Slint's `Control`, and `ctrl` (⌃) is `Meta` on macOS.
pub fn modifier_code(modifier: Modifier) -> Option<char> {
    match modifier {
        Modifier::Secondary => Some(codes::CONTROL),
        Modifier::Ctrl => Some(if cfg!(target_os = "macos") {
            codes::META
        } else {
            codes::CONTROL
        }),
        Modifier::Shift => Some(codes::SHIFT),
        Modifier::Alt => Some(codes::ALT),
        Modifier::Space => Some(codes::SPACE),
    }
}

/// The Slint `scroll-event` modifier flags for a flow `wheel` step's DOM modifiers:
/// `(control, meta, shift)` as `pairdraw_desktop::App::wheel` expects them.
///
/// The Rust app's scroll callback receives Slint's names, which on macOS are swapped relative to
/// the DOM (`App::wheel` swaps them back): DOM `metaKey` (⌘, `secondary`) is Slint `control`, and
/// DOM `ctrlKey` (⌃, `ctrl`) is Slint `meta`.
pub fn wheel_flags(mods: &[Modifier]) -> (bool, bool, bool) {
    let shift = mods.contains(&Modifier::Shift);
    if cfg!(target_os = "macos") {
        let control = mods.contains(&Modifier::Secondary);
        let meta = mods.contains(&Modifier::Ctrl);
        (control, meta, shift)
    } else {
        let control = mods.contains(&Modifier::Ctrl) || mods.contains(&Modifier::Secondary);
        (control, false, shift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gpui_kit_spellings() {
        let chord = KeyChord::parse("secondary-shift-z").expect("chord");
        assert_eq!(chord.key(), 'z');
        assert_eq!(chord.modifiers(), &[Modifier::Secondary, Modifier::Shift]);
        assert_eq!(chord.modifier_codes().len(), 2);

        let chord = KeyChord::parse("f").expect("chord");
        assert_eq!(chord.key(), 'f');
        assert!(chord.modifiers().is_empty());

        let chord = KeyChord::parse("shift-down").expect("chord");
        assert_eq!(chord.key(), codes::DOWN);
        assert_eq!(chord.modifiers(), &[Modifier::Shift]);

        let chord = KeyChord::parse("secondary-equal").expect("chord");
        assert_eq!(chord.key(), '=');
        assert_eq!(chord.modifiers(), &[Modifier::Secondary]);

        let chord = KeyChord::parse("plus").expect("chord");
        assert_eq!(chord.key(), '=');
        assert_eq!(chord.modifiers(), &[Modifier::Shift]);

        let chord = KeyChord::parse("secondary--").expect("chord");
        assert_eq!(chord.key(), '-');
        assert_eq!(chord.modifiers(), &[Modifier::Secondary]);

        assert_eq!(KeyChord::parse("shift-1").expect("chord").key(), '1');
        assert_eq!(
            KeyChord::parse("secondary-minus").expect("chord").key(),
            '-'
        );
        assert_eq!(
            KeyChord::parse("escape").expect("chord").key(),
            codes::ESCAPE
        );
        assert_eq!(KeyChord::parse("right").expect("chord").key(), codes::RIGHT);
    }

    #[test]
    fn rejects_unknown_keys_and_conflicting_modifiers() {
        assert!(KeyChord::parse("secondary-bogus").is_err());
        assert!(KeyChord::parse("secondary-ctrl-z").is_err());
        assert!(KeyChord::parse("nonsense-z").is_err());
    }

    #[test]
    fn maps_dom_wheel_modifiers_to_slint_flags() {
        let (control, meta, shift) = wheel_flags(&[Modifier::Ctrl]);
        if cfg!(target_os = "macos") {
            assert!(!control && meta && !shift);
        } else {
            assert!(control && !meta && !shift);
        }
        let (control, meta, shift) = wheel_flags(&[Modifier::Secondary, Modifier::Shift]);
        assert!(control && !meta && shift);
    }

    #[test]
    fn secondary_is_slint_control_and_ctrl_is_meta_on_macos() {
        assert_eq!(
            modifier_code(Modifier::Secondary).expect("code"),
            codes::CONTROL
        );
        let ctrl = modifier_code(Modifier::Ctrl).expect("code");
        assert_eq!(
            ctrl,
            if cfg!(target_os = "macos") {
                codes::META
            } else {
                codes::CONTROL
            }
        );
    }
}
