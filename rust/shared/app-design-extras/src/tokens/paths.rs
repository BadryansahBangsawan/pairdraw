//! The `pathe` POSIX path operations the token link helpers call (`dirname`, `relative`,
//! `resolve`, `isAbsolute`): normalized with `/`, as the desktop's document folder is recorded.

pub fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
}

/// `pathe.normalize`: collapses `//`, resolves `.` and `..`, trims a trailing slash.
pub fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_owned()
    } else {
        joined
    }
}

/// `pathe.dirname`.
pub fn dirname(path: &str) -> String {
    let normalized = normalize(path);
    match normalized.rfind('/') {
        None => ".".to_owned(),
        Some(0) => "/".to_owned(),
        Some(at) => normalized[..at].to_owned(),
    }
}

/// `pathe.resolve(base, path)`: an absolute `path` wins, else normalized under `base`.
pub fn resolve(base: &str, path: &str) -> String {
    if is_absolute(path) {
        normalize(path)
    } else if path.is_empty() {
        normalize(base)
    } else {
        normalize(&format!("{}/{path}", normalize(base)))
    }
}

/// `pathe.relative(from, to)` for two absolute paths.
pub fn relative(from: &str, to: &str) -> String {
    if !is_absolute(from) || !is_absolute(to) {
        return to.to_owned();
    }
    let from_normalized = normalize(from);
    let to_normalized = normalize(to);
    let from_parts: Vec<&str> = from_normalized
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    let to_parts: Vec<&str> = to_normalized.split('/').filter(|p| !p.is_empty()).collect();
    let mut common = 0;
    while common < from_parts.len()
        && common < to_parts.len()
        && from_parts[common] == to_parts[common]
    {
        common += 1;
    }
    let mut out: Vec<&str> = Vec::new();
    out.extend(std::iter::repeat_n(
        "..",
        from_parts.len().saturating_sub(common),
    ));
    out.extend_from_slice(&to_parts[common..]);
    out.join("/")
}
