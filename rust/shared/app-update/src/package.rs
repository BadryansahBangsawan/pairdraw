//! The package: its download and the proof that the release key signed it.

use std::io::Read;

use base64::{Engine as _, prelude::BASE64_STANDARD};
use minisign_verify::{PublicKey, Signature};

use crate::feed::{UpdateError, agent, parse_version};

/// The app is about 300 MB unpacked; a package beyond this is not one of ours.
const PACKAGE_LIMIT: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub downloaded: u64,
    /// None when the server does not say.
    pub total: Option<u64>,
}

/// Downloads the package at `url`. `progress` is told after every piece; its `false` stops the
/// download.
pub fn download(
    url: &str,
    progress: &mut dyn FnMut(Progress) -> bool,
) -> Result<Vec<u8>, UpdateError> {
    // No limit on the whole: a slow line may take its time. Cancelling is the person's.
    let mut response = agent(None)
        .get(url)
        .header("Accept", "application/octet-stream")
        .call()
        .map_err(|error| UpdateError::Network(error.to_string()))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(UpdateError::Network(format!(
            "the server answered {status}"
        )));
    }
    let total = response.body().content_length();
    if total.is_some_and(|total| total > PACKAGE_LIMIT) {
        return Err(UpdateError::Network("the package is too big".to_owned()));
    }
    let mut body = response
        .body_mut()
        .with_config()
        .limit(PACKAGE_LIMIT)
        .reader();
    let mut bytes = Vec::with_capacity(total.unwrap_or_default() as usize);
    let mut piece = vec![0; 64 * 1024];
    loop {
        let read = body
            .read(&mut piece)
            .map_err(|error| UpdateError::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&piece[..read]);
        let downloaded = bytes.len() as u64;
        if !progress(Progress { downloaded, total }) {
            return Err(UpdateError::Cancelled);
        }
    }
    if total.is_some_and(|total| total != bytes.len() as u64) {
        return Err(UpdateError::Network(
            "the download stopped before its end".to_owned(),
        ));
    }
    Ok(bytes)
}

/// Whether the holder of the release key signed exactly these bytes as `version`.
///
/// The version is in the signature's trusted comment, which the key also signs. Without this an
/// old package with its genuine signature could be offered as a new version.
pub fn prove(
    bytes: &[u8],
    signature: &str,
    public_key: &str,
    version: &str,
) -> Result<(), UpdateError> {
    let bad = |why: String| UpdateError::Signature(why);
    let plain = |text: &str, what: &str| {
        BASE64_STANDARD
            .decode(text.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| bad(format!("{what} cannot be read")))
    };
    let key = PublicKey::decode(&plain(public_key, "the update key")?)
        .map_err(|error| bad(format!("the update key cannot be read: {error}")))?;
    let signature = Signature::decode(&plain(signature, "the update's signature")?)
        .map_err(|error| bad(format!("the update's signature cannot be read: {error}")))?;
    key.verify(bytes, &signature, false)
        .map_err(|error| bad(format!("the update is not signed by Pairdraw: {error}")))?;
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|part| part.trim().strip_prefix("version:"))
        .ok_or_else(|| bad("the update's signature names no version".to_owned()))?;
    if parse_version(signed)? != parse_version(version)? {
        return Err(bad(format!(
            "the update is signed as version {signed}, not {version}"
        )));
    }
    Ok(())
}
