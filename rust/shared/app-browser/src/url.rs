//! Which URLs the built-in browser may open (`src/app/browser/url.ts`).
//!
//! The browser is desktop-only and shows the page in a webview that holds none of the app's
//! data, so the policy is narrow: `http:` and `https:` only (`localhost` included, which is
//! where development hosts run), and nothing else. A refusal carries its reason so the toolbar
//! can say why.

use url::Url;

/// Why a URL was refused: nothing typed, a scheme the browser does not open, or no URL at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserUrlRejection {
    Empty,
    Scheme,
    Invalid,
}

impl BrowserUrlRejection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Scheme => "scheme",
            Self::Invalid => "invalid",
        }
    }
}

/// The URL the browser should load, or the reason it will not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserUrlPolicy {
    Ok {
        url: String,
    },
    Err {
        reason: BrowserUrlRejection,
        input: String,
    },
}

/// The schemes the browser opens.
pub const BROWSER_URL_SCHEMES: [&str; 2] = ["http", "https"];

fn is_browser_scheme(scheme: &str) -> bool {
    BROWSER_URL_SCHEMES
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(scheme))
}

/// `SCHEME`: `^([a-z][a-z0-9+.-]*):` with the `i` flag. Returns the matched prefix length.
fn scheme_prefix(value: &str) -> Option<usize> {
    let bytes = value.as_bytes();
    let first = *bytes.first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut at = 1;
    while at < bytes.len() {
        let b = bytes[at];
        if b == b':' {
            return Some(at + 1);
        }
        if !(b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-')) {
            return None;
        }
        at += 1;
    }
    None
}

/// `PORT_ONLY`: `^\d+(?:[/?#]|$)`.
fn port_only(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    let mut at = 0;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    if at == 0 {
        return false;
    }
    match bytes.get(at) {
        None => true,
        Some(b'/' | b'?' | b'#') => true,
        Some(_) => false,
    }
}

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c != '\u{0085}' && c.is_whitespace())
}

fn is_host_delimiter(c: char) -> bool {
    is_js_space(c) || matches!(c, '/' | '?' | '#' | ':')
}

fn tail_ok(rest: &str) -> bool {
    matches!(rest.chars().next(), None | Some('/' | '?' | '#'))
}

/// Consumes an optional `:digits` port and requires the tail delimiter or end.
fn host_tail_ok(rest: &str) -> bool {
    if let Some(after_colon) = rest.strip_prefix(':') {
        let digits = after_colon
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 {
            return false;
        }
        return tail_ok(&after_colon[digits..]);
    }
    tail_ok(rest)
}

/// The run before a delimiter, with whether it holds a dot that has at least one character on
/// each side (`[^\s/?#:]+\.[^\s/?#:]+`).
fn bare_domain_prefix(value: &str) -> Option<usize> {
    let mut end = 0;
    for (index, c) in value.char_indices() {
        if is_host_delimiter(c) {
            break;
        }
        end = index + c.len_utf8();
    }
    let run = &value[..end];
    let dot_inside = run
        .char_indices()
        .any(|(index, c)| c == '.' && index > 0 && index + 1 < run.len());
    if !dot_inside {
        return None;
    }
    Some(end)
}

/// `isBareHost`: `^(?:[^\s/?#:]+\.[^\s/?#:]+|localhost)(?::\d+)?(?:[/?#]|$)` with `i`.
fn is_bare_host(value: &str) -> bool {
    if let Some(end) = bare_domain_prefix(value) {
        return host_tail_ok(&value[end..]);
    }
    if let Some(rest) = value.get(..9)
        && rest.eq_ignore_ascii_case("localhost")
        && value.is_char_boundary(9)
    {
        return host_tail_ok(&value[9..]);
    }
    false
}

/// `guessScheme`: `https://` for a public host, `http://` for loopback.
fn guess_scheme(host: &str) -> String {
    let loopback = {
        let lower = host.to_ascii_lowercase();
        let tail = |rest: &str| matches!(rest.chars().next(), None | Some(':' | '/'));
        if let Some(rest) = lower.strip_prefix("localhost") {
            tail(rest)
        } else if let Some(mut rest) = lower.strip_prefix("127.") {
            let mut ok = true;
            for index in 0..3 {
                let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
                if digits == 0 || digits > 3 {
                    ok = false;
                    break;
                }
                rest = &rest[digits..];
                if index < 2 {
                    match rest.strip_prefix('.') {
                        Some(after) => rest = after,
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            ok && tail(rest)
        } else if let Some(rest) = lower.strip_prefix("[::1]") {
            tail(rest)
        } else {
            false
        }
    };
    format!("{}://{}", if loopback { "http" } else { "https" }, host)
}

/// The URL the browser should load, or the reason it will not. A bare host such as
/// `example.com` gets `https://`, except on loopback, which keeps `http://` because that is how
/// a local development server answers.
pub fn browser_url_policy(input: &str) -> BrowserUrlPolicy {
    let value = input.trim_matches(is_js_space);
    if value.is_empty() {
        return BrowserUrlPolicy::Err {
            reason: BrowserUrlRejection::Empty,
            input: input.to_owned(),
        };
    }

    let target = if let Some(prefix) = scheme_prefix(value)
        && !port_only(&value[prefix..])
    {
        value.to_owned()
    } else if is_bare_host(value) {
        guess_scheme(value)
    } else {
        return BrowserUrlPolicy::Err {
            reason: BrowserUrlRejection::Invalid,
            input: input.to_owned(),
        };
    };

    let Ok(url) = Url::parse(&target) else {
        return BrowserUrlPolicy::Err {
            reason: BrowserUrlRejection::Invalid,
            input: input.to_owned(),
        };
    };
    if !is_browser_scheme(url.scheme()) {
        return BrowserUrlPolicy::Err {
            reason: BrowserUrlRejection::Scheme,
            input: input.to_owned(),
        };
    }
    if url.host_str().is_none_or(str::is_empty) {
        return BrowserUrlPolicy::Err {
            reason: BrowserUrlRejection::Invalid,
            input: input.to_owned(),
        };
    }
    BrowserUrlPolicy::Ok {
        url: url.as_str().to_owned(),
    }
}

/// The address a page is shown under: its whole URL, minus the fragment no reload needs.
pub fn browser_display_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut parsed) => {
            parsed.set_fragment(None);
            parsed.as_str().to_owned()
        }
        Err(_) => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_http_and_normalizes_bare_hosts() {
        assert_eq!(
            browser_url_policy("https://example.com/a?b=c"),
            BrowserUrlPolicy::Ok {
                url: "https://example.com/a?b=c".into()
            }
        );
        assert_eq!(
            browser_url_policy("example.com:8080/docs"),
            BrowserUrlPolicy::Ok {
                url: "https://example.com:8080/docs".into()
            }
        );
        assert_eq!(
            browser_url_policy("localhost:3000"),
            BrowserUrlPolicy::Ok {
                url: "http://localhost:3000/".into()
            }
        );
        assert_eq!(
            browser_url_policy("http:example.com"),
            BrowserUrlPolicy::Ok {
                url: "http://example.com/".into()
            }
        );
    }

    #[test]
    fn refuses_other_schemes_empty_and_non_urls() {
        for input in [
            "file:///etc/passwd",
            "data:text/html,<h1>x</h1>",
            "javascript:alert(1)",
            "blob:https://example.com/abc",
            "chrome://settings",
            "vscode://file/tmp/x",
        ] {
            assert_eq!(
                browser_url_policy(input),
                BrowserUrlPolicy::Err {
                    reason: BrowserUrlRejection::Scheme,
                    input: input.into()
                }
            );
        }
        assert_eq!(
            browser_url_policy("   "),
            BrowserUrlPolicy::Err {
                reason: BrowserUrlRejection::Empty,
                input: "   ".into()
            }
        );
        assert_eq!(
            browser_url_policy("not a url"),
            BrowserUrlPolicy::Err {
                reason: BrowserUrlRejection::Invalid,
                input: "not a url".into()
            }
        );
    }

    #[test]
    fn display_url_drops_only_the_fragment() {
        assert_eq!(
            browser_display_url("https://example.com/a#section"),
            "https://example.com/a"
        );
        assert_eq!(browser_display_url("not a url"), "not a url");
    }
}
