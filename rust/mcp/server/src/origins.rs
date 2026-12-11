/// Origins allowed to call the local server from a desktop view.
pub const DESKTOP_APP_ORIGINS: &[&str] = &[
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

/// Parse a comma-separated CORS origin override.
pub fn parse_cors_origins(raw: Option<&str>) -> Option<Vec<String>> {
    let raw = raw?;
    let origins: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    if origins.is_empty() {
        None
    } else {
        Some(origins)
    }
}

/// Origins the server admits: configured ones + always the desktop app origins.
pub fn admitted_origins(cors_origin: Option<&[String]>, auth_enabled: bool) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(list) = cors_origin {
        for origin in list {
            if !auth_enabled && origin == "*" {
                continue;
            }
            if !out.iter().any(|existing| existing == origin) {
                out.push(origin.clone());
            }
        }
    }
    for origin in DESKTOP_APP_ORIGINS {
        if !out.iter().any(|existing| existing == origin) {
            out.push((*origin).to_owned());
        }
    }
    out
}

/// Whether `Origin` is allowed (missing `Origin` is allowed; local programs send none).
pub fn is_allowed_origin(origin: Option<&str>, allowed: &[String]) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    allowed.iter().any(|a| a == origin || a == "*")
}

/// Whether `Host` names this machine (`127.0.0.1`, `localhost`, `[::1]`, or `*.localhost`).
pub fn is_loopback_host(host: Option<&str>) -> bool {
    let Some(host) = host else {
        return true;
    };
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    let hostname = if let Some(rest) = lower.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return false;
        };
        let after = &rest[end + 1..];
        if !after.is_empty() {
            let Some(port) = after.strip_prefix(':') else {
                return false;
            };
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
        }
        &lower[..=end + 1]
    } else if let Some((h, port)) = lower.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        h
    } else {
        lower.as_str()
    };

    if hostname.is_empty() {
        return false;
    }
    hostname == "127.0.0.1"
        || hostname == "localhost"
        || hostname == "[::1]"
        || hostname.ends_with(".localhost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_host_checks() {
        assert!(is_loopback_host(None));
        assert!(is_loopback_host(Some("")));
        assert!(is_loopback_host(Some("127.0.0.1")));
        assert!(is_loopback_host(Some("127.0.0.1:7600")));
        assert!(is_loopback_host(Some("localhost:7600")));
        assert!(is_loopback_host(Some("[::1]:7600")));
        assert!(is_loopback_host(Some("pairdraw.localhost:1420")));
        assert!(!is_loopback_host(Some("evil.example")));
        assert!(!is_loopback_host(Some("evil.example:7600")));
    }

    #[test]
    fn origin_checks() {
        let allowed = admitted_origins(None, true);
        assert!(is_allowed_origin(None, &allowed));
        assert!(is_allowed_origin(Some("tauri://localhost"), &allowed));
        assert!(!is_allowed_origin(Some("https://evil.example"), &allowed));
    }
}
