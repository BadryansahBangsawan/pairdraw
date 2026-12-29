//! How WebKit names an origin on disk.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use super::bytes::Reader;
use crate::ReadError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    scheme: String,
    host: String,
    port: Option<u16>,
}

impl Origin {
    /// `tauri://localhost`, or with a port. Only plain host names, since WebKit escapes others.
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        let wrong = || ReadError::new(format!("{text} is not an origin"));
        let (scheme, rest) = text.split_once("://").ok_or_else(wrong)?;
        let (host, port) = match rest.split_once(':') {
            Some((host, port)) => (host, Some(port.parse().map_err(|_| wrong())?)),
            None => (rest, None),
        };
        let plain = |part: &str, more: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
        };
        if plain(scheme, "+-.") && plain(host, "-.") {
            Ok(Self {
                scheme: scheme.to_ascii_lowercase(),
                host: host.to_ascii_lowercase(),
                port,
            })
        } else {
            Err(wrong())
        }
    }

    /// The name of its folder or file in the older layout: `tauri_localhost_0`.
    pub fn identifier(&self) -> String {
        format!("{}_{}_{}", self.scheme, self.host, self.port.unwrap_or(0))
    }

    /// The name of its folder in the newer layout.
    pub fn salted_name(&self, salt: &[u8]) -> String {
        let port = self.port.map(|port| format!(":{port}")).unwrap_or_default();
        let hash = Sha256::new()
            .chain_update(format!("{}://{}{port}", self.scheme, self.host))
            .chain_update(salt)
            .finalize();
        URL_SAFE_NO_PAD.encode(hash)
    }
}

/// Whether `name` is an origin of the older layout, as `https_example.org_0` is.
pub fn is_identifier(name: &str) -> bool {
    name.split_once('_')
        .and_then(|(_, rest)| rest.rsplit_once('_'))
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok())
}

/// What the file `origin` of the newer layout says: the origin of the page at the top, and that of
/// the frame within it whose storage this is (`WebCorePersistentCoders.cpp`).
pub fn read_file(data: &[u8]) -> Result<(Origin, Origin), ReadError> {
    let mut reader = Reader::new(data);
    Ok((one(&mut reader)?, one(&mut reader)?))
}

fn one(reader: &mut Reader) -> Result<Origin, ReadError> {
    Ok(Origin {
        scheme: text(reader)?,
        host: text(reader)?,
        port: match reader.u8()? {
            0 => None,
            _ => Some(reader.u16()?),
        },
    })
}

fn text(reader: &mut Reader) -> Result<String, ReadError> {
    match reader.u32()? {
        // A string that is null, not empty.
        u32::MAX => Ok(String::new()),
        length => {
            let latin1 = reader.u8()? != 0;
            reader.text(length, latin1)
        }
    }
}
