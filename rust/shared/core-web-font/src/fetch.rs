//! HTTP behind a trait the way TS hides it behind `setWebFontFetch`: a recording, a test, and the
//! app's real client all implement [`WebFontFetch`], and nothing in the resolver knows which.

use std::time::Duration;

/// A request header set, such as Google's `user-agent` that picks the format of its stylesheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FetchInit {
    pub headers: Vec<(String, String)>,
}

impl FetchInit {
    pub fn none() -> Self {
        Self::default()
    }

    /// The one header unifont sends: the user agent whose format a provider serves.
    pub fn user_agent(agent: &str) -> Self {
        Self {
            headers: vec![("user-agent".to_owned(), agent.to_owned())],
        }
    }
}

/// What a fetch returned: enough of a response for a provider to read a stylesheet or a file.
#[derive(Clone, Debug)]
pub struct FetchResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl FetchResponse {
    pub fn new(status: u16, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body,
        }
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// `res.text()`: UTF-8, replacing invalid bytes.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// `res.json()`.
    pub fn json(&self) -> Result<serde_json::Value, FetchError> {
        serde_json::from_slice(&self.body)
            .map_err(|error| FetchError(format!("Invalid JSON response: {error}")))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FetchError(pub String);

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FetchError {}

/// The one call the resolver and the providers make, as TS `WebFontFetch`.
pub trait WebFontFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError>;
}

/// The timeout `WEB_FONT_FETCH_TIMEOUT_MS` bounds a download by.
pub const WEB_FONT_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// A blocking `ureq` client for the app: no runtime, one pooled agent, the manager's timeout.
pub struct UreqFetch {
    agent: ureq::Agent,
}

impl UreqFetch {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(WEB_FONT_FETCH_TIMEOUT))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
        }
    }
}

impl Default for UreqFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl WebFontFetch for UreqFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let mut request = self.agent.get(url);
        for (name, value) in &init.headers {
            request = request.header(name.as_str(), value.as_str());
        }
        match request.call() {
            Ok(mut response) => {
                let status = response.status().as_u16();
                let headers = response
                    .headers()
                    .iter()
                    .filter_map(|(name, value)| {
                        Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
                    })
                    .collect();
                let body = response
                    .body_mut()
                    .read_to_vec()
                    .map_err(|error| FetchError(error.to_string()))?;
                Ok(FetchResponse {
                    status,
                    headers,
                    body,
                })
            }
            Err(ureq::Error::StatusCode(status)) => Ok(FetchResponse::new(status, Vec::new())),
            Err(error) => Err(FetchError(error.to_string())),
        }
    }
}
