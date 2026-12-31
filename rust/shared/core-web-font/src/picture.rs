//! A picture an agent names by its address. The address is a stranger's: it is asked for with limits, and never on this
//! computer or its network, where a request from inside could read or change what is closed to the web.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

/// The whole download: asking, following redirects and reading.
const TIME: Duration = Duration::from_secs(12);
const REDIRECTS: u32 = 4;

const INSIDE: &str = "Pairdraw does not fetch pictures from this computer or its network. Pass the picture as image_data (Base64) instead.";

/// Whether an address is one on the web, not this computer, its network or a group of computers.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_multicast()
        || a == 0
        // Reserved, with the broadcast address.
        || a >= 240
        // Between a provider and its customers.
        || (a == 100 && (64..128).contains(&b))
        || (a, b, c) == (192, 0, 0)
        // Tests of networks.
        || (a == 198 && (18..20).contains(&b)))
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let part = address.segments();
    let v4 = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match part {
        // An IPv4 address written as IPv6: mapped, or translated on its way.
        [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => v4(high, low),
        // A tunnel to an IPv4 address.
        [0x2002, high, low, ..] => v4(high, low),
        // What is routed on the web; loopback, link-local, unique local and multicast are outside it.
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

/// Looks a host up as `ureq` does, and answers only with addresses on the web. `ureq` connects to what this answers, for
/// the first request and after every redirect, so what is checked is what is connected to.
#[derive(Debug)]
struct OnTheWeb {
    system: DefaultResolver,
    allowed: fn(IpAddr) -> bool,
}

impl Resolver for OnTheWeb {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.system.resolve(uri, config, timeout)?;
        if found
            .iter()
            .all(|one: &SocketAddr| (self.allowed)(one.ip()))
        {
            Ok(found)
        } else {
            Err(ureq::Error::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                INSIDE,
            )))
        }
    }
}

/// The bytes at an `http` or `https` address, or why there are none, for the agent. `most` is the largest picture.
pub fn fetch_picture(url: &str, most: u64) -> Result<Vec<u8>, String> {
    fetch(url, most, is_public, TIME)
}

fn fetch(
    url: &str,
    most: u64,
    allowed: fn(IpAddr) -> bool,
    time: Duration,
) -> Result<Vec<u8>, String> {
    let config = Config::builder()
        .timeout_global(Some(time))
        .max_redirects(REDIRECTS)
        // A proxy would look the host up itself, and could reach what this must not.
        .proxy(None)
        .build();
    let resolver = OnTheWeb {
        system: DefaultResolver::default(),
        allowed,
    };
    let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), resolver);
    let said = |error: ureq::Error| match error {
        ureq::Error::Io(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            error.to_string()
        }
        ureq::Error::StatusCode(status) => {
            format!("Unable to fetch image. Response status: {status}")
        }
        ureq::Error::BodyExceedsLimit(_) => "Image is too large".to_owned(),
        ureq::Error::Timeout(_) => format!(
            "Unable to fetch image: no answer within {} seconds",
            time.as_secs()
        ),
        error => format!("Unable to fetch image: {error}"),
    };
    let url = url::Url::parse(url).map_err(|error| format!("Unable to fetch image: {error}"))?;
    let mut response = agent.get(url.as_str()).call().map_err(said)?;
    if response
        .body()
        .content_length()
        .is_some_and(|length| length > most)
    {
        return Err("Image is too large".to_owned());
    }
    response
        .body_mut()
        .with_config()
        .limit(most)
        .read_to_vec()
        .map_err(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    #[test]
    fn only_addresses_on_the_web_are_public() {
        for inside in [
            "127.0.0.1",
            "127.9.9.9",
            "0.0.0.0",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fd00::1",
            "fc00::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:7f00:1::",
            "::127.0.0.1",
        ] {
            assert!(!is_public(inside.parse().expect(inside)), "{inside}");
        }
        for outside in [
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "2606:4700:4700::1111",
            "::ffff:1.1.1.1",
            "64:ff9b::101:101",
        ] {
            assert!(is_public(outside.parse().expect(outside)), "{outside}");
        }
    }

    #[test]
    fn this_computer_is_not_asked() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        listener.set_nonblocking(true).expect("not blocking");
        let port = listener.local_addr().expect("an address").port();
        for host in [
            "127.0.0.1",
            "localhost",
            "0.0.0.0",
            "[::1]",
            "[::ffff:127.0.0.1]",
        ] {
            let said = fetch_picture(&format!("http://{host}:{port}/a.png"), 100);
            assert_eq!(said, Err(INSIDE.to_owned()), "{host}");
        }
        assert!(listener.accept().is_err());
    }

    #[test]
    fn an_address_with_a_space_is_asked_for_as_a_browser_does() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a request");
            let mut asked = [0; 2048];
            let length = stream.read(&mut asked).expect("what was asked");
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok");
            String::from_utf8_lossy(&asked[..length]).into_owned()
        });
        let url = format!("http://127.0.0.1:{port}/My photo é.png");
        assert_eq!(fetch(&url, 100, |_| true, TIME), Ok(b"ok".to_vec()));
        let asked = server.join().expect("the server");
        assert!(
            asked.starts_with("GET /My%20photo%20%C3%A9.png "),
            "{asked}"
        );
    }

    /// Answers every request with the next of `answers`, and says how many came.
    fn serve(answers: Vec<String>) -> (u16, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let thread = std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().expect("a request");
                let _ = stream.read(&mut [0; 2048]);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (port, thread)
    }

    fn with_loopback(address: IpAddr) -> bool {
        address == IpAddr::V4(Ipv4Addr::LOCALHOST) || is_public(address)
    }

    const SECONDS: Duration = Duration::from_secs(5);

    #[test]
    fn a_redirect_is_checked_like_the_first_address() {
        let inside = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.2:9/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (port, served) = serve(vec![inside.to_owned()]);
        let said = fetch(
            &format!("http://127.0.0.1:{port}/"),
            100,
            with_loopback,
            SECONDS,
        );
        assert_eq!(said, Err(INSIDE.to_owned()));
        served.join().expect("served");
    }

    #[test]
    fn a_picture_comes_up_to_its_limit() {
        let full = |body: &str, length: bool| {
            let length = if length {
                format!("Content-Length: {}\r\n", body.len())
            } else {
                String::new()
            };
            format!("HTTP/1.1 200 OK\r\n{length}Connection: close\r\n\r\n{body}")
        };
        let (port, served) = serve(vec![
            full("0123456789", true),
            full("0123456789", true),
            full("0123456789", false),
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
        ]);
        let get = |most| {
            fetch(
                &format!("http://127.0.0.1:{port}/"),
                most,
                with_loopback,
                SECONDS,
            )
        };
        assert_eq!(get(10), Ok(b"0123456789".to_vec()));
        assert_eq!(get(9), Err("Image is too large".to_owned()));
        assert_eq!(get(9), Err("Image is too large".to_owned()));
        assert_eq!(
            get(9),
            Err("Unable to fetch image. Response status: 404".to_owned())
        );
        served.join().expect("served");
    }

    #[test]
    fn a_server_that_never_answers_is_left() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let time = Duration::from_secs(1);
        let said = fetch(&format!("http://127.0.0.1:{port}/"), 9, with_loopback, time);
        assert_eq!(
            said,
            Err("Unable to fetch image: no answer within 1 seconds".to_owned())
        );
    }
}
