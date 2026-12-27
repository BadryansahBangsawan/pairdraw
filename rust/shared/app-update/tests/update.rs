//! A whole update against a server of its own, and every way it must refuse one.

use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    sync::Arc,
};

use app_update::{Feed, Progress, UpdateError, check, download, prove};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use minisign::{KeyAlgorithm, KeyPair};

struct Key {
    pair: KeyPair,
    public: String,
}

impl Key {
    fn new() -> Self {
        let pair =
            KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("a key pair");
        let public = pair.pk.to_box().expect("a public key").to_string();
        Self {
            pair,
            public: BASE64_STANDARD.encode(public),
        }
    }

    fn sign(&self, bytes: &[u8], comment: &str) -> String {
        let signature = minisign::sign(
            Some(&self.pair.pk),
            &self.pair.sk,
            bytes,
            Some(comment),
            Some("signature from a test"),
        )
        .expect("a signature");
        BASE64_STANDARD.encode(signature.to_string())
    }
}

/// Answers every path in `pages` and 404 for the rest, until the test ends.
fn serve(pages: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let pages = Arc::new(pages);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let pages = pages.clone();
            std::thread::spawn(move || {
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") {
                    if stream.read(&mut byte).unwrap_or(0) == 0 {
                        return;
                    }
                    request.push(byte[0]);
                }
                let line = String::from_utf8_lossy(&request);
                let path = line.split(' ').nth(1).unwrap_or_default();
                let page = pages.iter().find(|(name, _)| *name == path);
                let (status, body) = match page {
                    Some((_, body)) => ("200 OK", body.as_slice()),
                    None => ("404 Not Found", &b""[..]),
                };
                _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                _ = stream.write_all(body);
            });
        }
    });
    address
}

fn quiet(_: Progress) -> bool {
    true
}

#[test]
fn the_newest_release_is_found_and_downloaded_whole() {
    let key = Key::new();
    let package = vec![7; 300_000];
    let signature = key.sign(
        &package,
        "timestamp:1\tfile:Pairdraw.app.tar.gz\tversion:1.0.0",
    );
    let packages = serve(vec![("/package", package.clone())]);
    let feed = format!(
        r#"{{"version":"1.0.0","notes":"New","platforms":{{"test-chip":{{"url":"{packages}/package","signature":"{signature}"}}}}}}"#
    );
    let server = serve(vec![("/latest.json", feed.into_bytes())]);
    let feed =
        Feed::new(Some(&format!("{server}/latest.json")), Some(&key.public)).expect("a feed");

    assert_eq!(check(&feed, "1.0.0", "test-chip"), Ok(None));
    let release = check(&feed, "0.22.5", "test-chip")
        .expect("an answer")
        .expect("a newer one");
    let mut seen = Vec::new();
    let bytes = download(&release.url, &mut |progress| {
        seen.push(progress);
        true
    })
    .expect("the package");
    assert_eq!(bytes, package);
    assert!(seen.is_sorted_by_key(|progress| progress.downloaded));
    let whole = Progress {
        downloaded: 300_000,
        total: Some(300_000),
    };
    assert_eq!(seen.last(), Some(&whole));
    assert_eq!(
        prove(
            &bytes,
            &release.signature,
            &feed.public_key,
            &release.version
        ),
        Ok(())
    );
}

#[test]
fn a_server_without_a_release_and_a_stopped_download_are_told_apart() {
    let server = serve(vec![("/package", vec![7; 300_000])]);
    let feed = Feed::new(Some(&format!("{server}/latest.json")), Some("key")).expect("a feed");
    assert_eq!(
        check(&feed, "0.22.5", "test-chip"),
        Err(UpdateError::NoRelease)
    );
    assert_eq!(
        download(&format!("{server}/package"), &mut |_| false),
        Err(UpdateError::Cancelled)
    );
    assert!(matches!(
        download(&format!("{server}/gone"), &mut quiet),
        Err(UpdateError::Network(why)) if why.contains("404")
    ));
}

#[test]
fn only_what_the_release_key_signed_as_this_version_is_accepted() {
    let (key, other) = (Key::new(), Key::new());
    let comment = "timestamp:1\tfile:Pairdraw.app.tar.gz\tversion:1.0.0";
    let good = key.sign(b"package", comment);
    let refused = |bytes: &[u8], signature: &str, version: &str| {
        prove(bytes, signature, &key.public, version)
            .expect_err("refused")
            .to_string()
    };
    assert_eq!(prove(b"package", &good, &key.public, "1.0.0"), Ok(()));
    assert!(refused(b"Package", &good, "1.0.0").contains("not signed by Pairdraw"));
    assert!(refused(b"package", &other.sign(b"package", comment), "1.0.0").contains("not signed"));
    // An old package with its genuine signature, offered as a new version.
    assert!(refused(b"package", &good, "1.0.1").contains("signed as version 1.0.0, not 1.0.1"));
    let nameless = key.sign(b"package", "timestamp:1\tfile:Pairdraw.app.tar.gz");
    assert!(refused(b"package", &nameless, "1.0.0").contains("names no version"));
    assert!(refused(b"package", "no signature", "1.0.0").contains("cannot be read"));
    // The version in the comment was changed after signing.
    let plain = String::from_utf8(BASE64_STANDARD.decode(&good).expect("base64")).expect("text");
    let forged = BASE64_STANDARD.encode(plain.replace("version:1.0.0", "version:1.0.1"));
    assert!(refused(b"package", &forged, "1.0.1").contains("not signed"));
}

/// The release that is out now, with the key inside the installed app. Needs the internet:
/// `cargo test --test update -- --ignored`, with the feed in PAIRDRAW_UPDATE_ENDPOINT and
/// PAIRDRAW_UPDATE_PUBLIC_KEY.
#[test]
#[ignore = "downloads the real release"]
fn the_published_release_is_accepted() {
    let given = |name: &str| std::env::var(name).ok();
    let feed = Feed::new(
        given("PAIRDRAW_UPDATE_ENDPOINT").as_deref(),
        given("PAIRDRAW_UPDATE_PUBLIC_KEY").as_deref(),
    )
    .expect("the feed in the environment");
    let release = check(&feed, "0.1.0", &app_update::platform())
        .expect("an answer")
        .expect("a release");
    let bytes = download(&release.url, &mut quiet).expect("the package");
    println!("{} with {} bytes", release.version, bytes.len());
    prove(
        &bytes,
        &release.signature,
        &feed.public_key,
        &release.version,
    )
    .expect("signed");
}
