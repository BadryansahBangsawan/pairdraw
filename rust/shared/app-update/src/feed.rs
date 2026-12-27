//! What the newest release is.

use std::{fmt, time::Duration};

use semver::Version;
use serde_json::Value;

/// A feed is a few kilobytes; more than this is not one.
const FEED_LIMIT: u64 = 4 * 1024 * 1024;
const FEED_TIMEOUT: Duration = Duration::from_secs(20);

/// Where this build looks for updates and the key they must be signed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub endpoint: String,
    /// Base64 of a minisign public key file, as the release tools keep it.
    pub public_key: String,
}

impl Feed {
    /// None when one of the two is missing or empty: such a build never looks for updates, so a
    /// local build or a fork does not install another product's releases.
    pub fn new(endpoint: Option<&str>, public_key: Option<&str>) -> Option<Self> {
        let given = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Some(Self {
            endpoint: given(endpoint)?,
            public_key: given(public_key)?,
        })
    }
}

/// A release newer than the running app, with a package for this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// The release's section of `CHANGELOG.md`, as Markdown.
    pub notes: String,
    pub url: String,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateError {
    /// There is no feed yet: nothing was released.
    NoRelease,
    Network(String),
    /// The feed cannot be read or offers nothing for this computer.
    Feed(String),
    /// The download is not what the release key signed.
    Signature(String),
    Install(String),
    Cancelled,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRelease => f.write_str("no release has been published"),
            Self::Network(why) | Self::Feed(why) | Self::Signature(why) | Self::Install(why) => {
                f.write_str(why)
            }
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// The feed's name for this computer, as `darwin-aarch64`.
pub fn platform() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{system}-{}", std::env::consts::ARCH)
}

pub(crate) fn agent(timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(timeout)
            .timeout_connect(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .user_agent("pairdraw-updater")
            .build(),
    )
}

/// The newest release when it is newer than `current`; None when the app is up to date.
pub fn check(feed: &Feed, current: &str, platform: &str) -> Result<Option<Release>, UpdateError> {
    let mut response = agent(Some(FEED_TIMEOUT))
        .get(&feed.endpoint)
        .header("Accept", "application/json")
        .call()
        .map_err(|error| UpdateError::Network(error.to_string()))?;
    match response.status().as_u16() {
        200 => {}
        204 => return Ok(None),
        404 => return Err(UpdateError::NoRelease),
        status => {
            return Err(UpdateError::Network(format!(
                "the server answered {status}"
            )));
        }
    }
    let text = response
        .body_mut()
        .with_config()
        .limit(FEED_LIMIT)
        .read_to_string()
        .map_err(|error| UpdateError::Network(error.to_string()))?;
    newer_release(&text, current, platform)
}

/// Reads a feed. Split from [`check`] so its answers can be tested without a server.
pub(crate) fn newer_release(
    text: &str,
    current: &str,
    platform: &str,
) -> Result<Option<Release>, UpdateError> {
    let bad = |why: String| UpdateError::Feed(why);
    let feed: Value = serde_json::from_str(text)
        .map_err(|error| bad(format!("the update feed is damaged: {error}")))?;
    let word = |value: &Value, key: &str| value[key].as_str().map(str::to_owned);
    let version =
        word(&feed, "version").ok_or_else(|| bad("the update feed names no version".to_owned()))?;
    if parse_version(&version)? <= parse_version(current)? {
        return Ok(None);
    }
    let package = &feed["platforms"][platform];
    let (Some(url), Some(signature)) = (word(package, "url"), word(package, "signature")) else {
        return Err(bad(format!(
            "version {version} has no package for {platform}"
        )));
    };
    Ok(Some(Release {
        version: version.trim_start_matches('v').to_owned(),
        notes: word(&feed, "notes").unwrap_or_default().trim().to_owned(),
        url,
        signature,
    }))
}

pub(crate) fn parse_version(text: &str) -> Result<Version, UpdateError> {
    Version::parse(text.trim().trim_start_matches('v'))
        .map_err(|error| UpdateError::Feed(format!("\"{text}\" is not a version: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"{
        "version": "1.0.0",
        "notes": " New window. ",
        "platforms": {
            "darwin-aarch64": { "url": "https://example.test/a.tar.gz", "signature": "c2ln" },
            "linux-x86_64": { "url": "https://example.test/a.AppImage" }
        }
    }"#;

    fn found(current: &str) -> Option<String> {
        newer_release(FEED, current, "darwin-aarch64")
            .expect("a good feed")
            .map(|release| release.version)
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        assert_eq!(found("0.22.5").as_deref(), Some("1.0.0"));
        assert_eq!(found("1.0.0-beta.1").as_deref(), Some("1.0.0"));
        assert_eq!(found("1.0.0"), None);
        assert_eq!(found("1.0.1-beta.1"), None);
    }

    #[test]
    fn a_release_is_read_whole() {
        let release = newer_release(FEED, "0.22.5", "darwin-aarch64")
            .expect("a good feed")
            .expect("a newer one");
        assert_eq!(release.notes, "New window.");
        assert_eq!(release.url, "https://example.test/a.tar.gz");
        assert_eq!(release.signature, "c2ln");
    }

    #[test]
    fn a_feed_that_cannot_be_used_says_why() {
        let why = |text: &str, platform: &str| {
            newer_release(text, "0.22.5", platform)
                .expect_err("a bad feed")
                .to_string()
        };
        assert!(why("<html>", "darwin-aarch64").contains("damaged"));
        assert!(why("{}", "darwin-aarch64").contains("names no version"));
        assert!(why(r#"{"version":"new"}"#, "darwin-aarch64").contains("not a version"));
        assert!(why(FEED, "darwin-x86_64").contains("no package for darwin-x86_64"));
        // A package without a signature is no package.
        assert!(why(FEED, "linux-x86_64").contains("no package for linux-x86_64"));
    }

    #[test]
    fn a_build_without_a_feed_has_none() {
        assert_eq!(Feed::new(None, Some("key")), None);
        assert_eq!(Feed::new(Some("https://example.test"), Some(" ")), None);
        assert!(Feed::new(Some("https://example.test"), Some("key")).is_some());
    }
}
