//! Fetches files from other computers than the ntfy server. Their addresses come from whoever sent the message.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use anyhow::{Result, bail};
use reqwest::{
    Client, Response, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect,
};

const MOST_REDIRECTS: usize = 5;
const AT_HOME: &str = "it is on a computer in your own network, so it is only loaded when you ask for it";

/// Which computers may be asked for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Only the ntfy server itself.
    Server,
    /// Any on the internet as well. Nobody asked for this file, so its address must not make us press the
    /// buttons of a router, or of anything else that trusts its own network.
    Internet,
    /// Wherever it is, because the user asked for it, or trusts everyone who sends to its topic.
    Anywhere,
}

/// Without the login or the certificate of any server.
pub async fn fetch(url: &str, reach: Reach) -> Result<Response> {
    let url = Url::parse(url)?;
    let only_internet = reach != Reach::Anywhere;
    if only_internet && is_named_at_home(&url) {
        bail!(AT_HOME);
    }
    let follow = redirect::Policy::custom(move |attempt| {
        let was_secret = attempt.previous().last().is_some_and(|from| from.scheme() == "https");
        if attempt.previous().len() > MOST_REDIRECTS {
            attempt.error("the server redirects too often")
        } else if was_secret && attempt.url().scheme() != "https" {
            attempt.error("the server redirects to an address without encryption")
        } else if only_internet && is_named_at_home(attempt.url()) {
            attempt.error(AT_HOME)
        } else {
            attempt.follow()
        }
    });
    let mut client = Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .referer(false)
        .redirect(follow);
    if only_internet {
        client = client.dns_resolver(Arc::new(Internet));
    }
    let response = client.build()?.get(url).send().await.map_err(reqwest::Error::without_url)?;
    if !response.status().is_success() {
        bail!("the server answered {}", response.status());
    }
    Ok(response)
}

/// Whether the address itself has the number of a computer that is not on the internet. Names are looked at
/// when they are looked up.
fn is_named_at_home(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_start_matches('[').trim_end_matches(']');
    host.parse().is_ok_and(|ip| !is_on_internet(ip))
}

/// Finds only computers on the internet. The connection goes to the very address that was looked at.
struct Internet;

impl Resolve for Internet {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            let outside: Vec<SocketAddr> = found.into_iter().filter(|at| is_on_internet(at.ip())).collect();
            if outside.is_empty() {
                return Err(AT_HOME.into());
            }
            Ok(Box::new(outside.into_iter()) as Addrs)
        })
    }
}

fn is_on_internet(ip: IpAddr) -> bool {
    // The test of the service has no other computer than this one.
    if cfg!(debug_assertions) && !cfg!(test) && std::env::var_os("NTFLY_TEST_HOME").is_some() {
        return true;
    }
    match ip {
        IpAddr::V4(ip) => is_v4_on_internet(ip),
        IpAddr::V6(ip) => {
            let parts = ip.segments();
            let inner = |high: u16, low: u16| {
                let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
                is_v4_on_internet(Ipv4Addr::new(a, b, c, d))
            };
            match parts {
                // An old address in a new one, as it is, or behind a translator.
                [0, 0, 0, 0, 0, 0xffff | 0, high, low] if ip != Ipv6Addr::LOCALHOST => inner(high, low),
                [0x64, 0xff9b, 0, 0, 0, 0, high, low] | [0x2002, high, low, ..] => inner(high, low),
                [0x2001, 0xdb8, ..] => false,
                // Everything that is given out so far.
                _ => parts[0] & 0xe000 == 0x2000,
            }
        }
    }
}

fn is_v4_on_internet(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a >= 224
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        // Shared by the customers of a provider, and used by Tailscale.
        || a == 100 && b & 0xc0 == 64
        || a == 192 && b == 0 && c == 0
        || a == 198 && b & 0xfe == 18)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_home_from_the_internet() {
        for home in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:192.168.1.1",
            "::7f00:1",
            "64:ff9b::c0a8:101",
            "2002:c0a8:101::1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
        ] {
            assert!(!is_on_internet(home.parse().unwrap()), "{home}");
        }
        for outside in ["1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111", "::ffff:1.1.1.1"] {
            assert!(is_on_internet(outside.parse().unwrap()), "{outside}");
        }
        // Other ways to write the same numbers.
        for url in
            ["http://127.1/", "http://0x7f000001/", "http://2130706433/", "http://[::1]:80/", "http://192.168.1.1/"]
        {
            assert!(is_named_at_home(&Url::parse(url).unwrap()), "{url}");
        }
        assert!(!is_named_at_home(&Url::parse("https://example.com/").unwrap()));
    }

    /// A small server that redirects to itself once.
    async fn serve() -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = door.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut visitor, _) = door.accept().await.unwrap();
                let mut asked = [0; 1000];
                let size = visitor.read(&mut asked).await.unwrap();
                let answer = if asked[..size].starts_with(b"GET /there") {
                    "HTTP/1.1 302 Found\r\nLocation: /here\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                };
                visitor.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        port
    }

    #[tokio::test]
    async fn stays_out_of_the_home_network() {
        let port = serve().await;
        for host in ["127.0.0.1", "localhost", "[::ffff:127.0.0.1]"] {
            let url = format!("http://{host}:{port}/there");
            let refused = fetch(&url, Reach::Internet).await.unwrap_err();
            assert!(format!("{refused:#}").contains("own network"), "{refused:#}");
        }
        let url = format!("http://127.0.0.1:{port}/there");
        assert_eq!(fetch(&url, Reach::Anywhere).await.unwrap().text().await.unwrap(), "ok");
    }
}
