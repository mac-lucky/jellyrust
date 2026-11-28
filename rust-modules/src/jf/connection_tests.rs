//! connection-features slice: a server's reverse proxy headers, kept with its record, reach every
//! kind of request to it (the Jellyfin client, an image fetch, the media plane's open) and no
//! request to another origin (Seerr's, through the same door).
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

/// A loopback server answering every request `200 {}` and recording each one's path with the
/// names of the headers it carried.
struct Recorder {
    origin: crate::catalog::Origin,
    seen: Arc<Mutex<Vec<(String, Vec<String>)>>>,
}

impl Recorder {
    fn new() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = crate::catalog::Origin::http("127.0.0.1", i32::from(listener.local_addr().unwrap().port()));
        let seen = Arc::<Mutex<Vec<(String, Vec<String>)>>>::default();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                let mut head = Vec::new();
                let mut buf = [0u8; 2048];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                let mut lines = text.split("\r\n");
                let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().split('?').next().unwrap_or_default().to_owned();
                let names = lines.filter_map(|l| l.split_once(':')).map(|(n, _)| n.to_owned()).collect();
                log.lock().unwrap().push((path, names));
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
            }
        });
        Self { origin, seen }
    }

    fn carried(&self, name: &str) -> Vec<(String, bool)> {
        self.seen.lock().unwrap().iter().map(|(p, names)| (p.clone(), names.iter().any(|n| n == name))).collect()
    }
}

#[test]
fn proxy_headers_reach_every_request_to_their_server_and_no_other() {
    let _g = nj_base::testlock::serial();
    let (jf, seerr) = (Recorder::new(), Recorder::new());
    crate::jf::store::forget_everything();
    crate::jf::store::set_headers(&jf.origin.base(), vec![crate::jf::store::ProxyHeader {
        name: "CF-Access-Client-Id".into(), value: "client-id-123".into(), enabled: true }]);
    let c = crate::catalog::unregistered_client(jf.origin.clone(), "tok", "cid");
    // the Jellyfin client
    let _ = super::Jf::for_sign_in(&c, "").get::<super::models::UserDto>("/Users/Me");
    // an image fetch, the poster store's door
    let _ = c.fetch_built("/Items/abc/Images/Primary?fillWidth=300&ApiKey=tok");
    // playback: the media plane's plaintext open of a stream URL
    let (host, path) = (std::ffi::CString::new("127.0.0.1").unwrap(), std::ffi::CString::new("/Videos/abc/stream.mkv?static=true").unwrap());
    let mut hs = nj_net::stream::http_stream_boxed();
    let _ = nj_net::stream::http_open(&mut *hs, host.as_ptr(), jf.origin.port(), path.as_ptr(), std::ptr::null(), "GET");
    nj_net::stream::http_close(&mut *hs);
    // Seerr, at another origin, through the same request door
    let _ = crate::http::request(&seerr.origin, "/api/v1/status", crate::http::Method::Get, &[crate::http::ACCEPT_JSON], None);
    let mine = jf.carried("CF-Access-Client-Id");
    assert_eq!(mine.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["/Users/Me", "/Items/abc/Images/Primary", "/Videos/abc/stream.mkv"]);
    assert!(mine.iter().all(|(_, carried)| *carried), "{mine:?}");
    assert_eq!(seerr.carried("CF-Access-Client-Id"), [("/api/v1/status".to_owned(), false)], "another origin gets none");
    crate::jf::store::forget_everything();
    assert!(nj_net::net::proxy_headers::lines_for(&jf.origin).is_empty());
}

/// **Any answer from the server ends a Wake-on-LAN wake**, whichever path asked: the sign-in's own
/// lookup (`auth::probe`, not `Jf`), so the sign-in page stops saying it is waking the server once
/// the server has answered.
#[test]
fn any_answer_ends_a_wake_whoever_asked() {
    let _g = nj_base::testlock::serial();
    let server = Recorder::new();
    let _packets = crate::jf::wol::record_packets_for_test(|_| true);
    crate::jf::wol::hold_waking(std::time::Instant::now(), std::time::Duration::from_secs(60));
    assert!(crate::jf::wol::waking());
    let _ = crate::jf::auth::probe(&server.origin, "cid");
    assert!(!crate::jf::wol::waking(), "the sign-in's lookup was answered");
}

/// **Headers kept for an https address never go to a plain-http candidate of it.** A bare domain's
/// candidates are https:443, http:8096, https:8920 and http:80 (`jf::address`): while the lookup
/// tries them, only the https ones carry the headers, and a plain-http one that answers does not
/// take them over. A plain-http address's headers go to every candidate, none less protected.
#[test]
fn https_sign_in_headers_never_reach_a_plain_http_candidate() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-no-downgrade");
    crate::jf::store::forget_everything();
    let header = crate::jf::store::ProxyHeader { name: "CF-Access-Client-Secret".into(), value: "s3cret-value".into(), enabled: true };
    let lines = |o: &crate::catalog::Origin| nj_net::net::proxy_headers::lines_for(o).len();

    let domain = crate::jf::address::candidates("jf.example.com");
    let key = crate::jf::store::sign_in_key(&domain).unwrap();
    assert_eq!(key, "https://jf.example.com:443");
    crate::jf::store::set_headers(&key, vec![header.clone()]);
    let lookup = crate::jf::store::trying_sign_in(&domain);
    let carried: Vec<(String, usize)> = domain.iter().map(|o| (o.base(), lines(o))).collect();
    assert_eq!(carried, [("https://jf.example.com:443".to_owned(), 1), ("http://jf.example.com:8096".to_owned(), 0),
        ("https://jf.example.com:8920".to_owned(), 1), ("http://jf.example.com:80".to_owned(), 0)]);
    let plain = domain.iter().find(|o| o.port() == 80).unwrap();
    crate::jf::store::settle_sign_in(lookup, Some(plain));
    assert_eq!((crate::jf::store::headers_for(&key), crate::jf::store::headers_for(&plain.base())), (vec![header.clone()], vec![]),
        "a plain-http answer does not take them over");
    assert_eq!(domain.iter().map(lines).collect::<Vec<_>>(), [1, 0, 0, 0], "the lookup over, only the key has them");

    crate::jf::store::forget_everything();
    let local = crate::jf::address::candidates("10.0.0.9");
    let key = crate::jf::store::sign_in_key(&local).unwrap();
    assert_eq!(key, "http://10.0.0.9:8096");
    crate::jf::store::set_headers(&key, vec![header]);
    let lookup = crate::jf::store::trying_sign_in(&local);
    assert_eq!(local.iter().map(lines).collect::<Vec<_>>(), [1, 1, 1, 1], "a plain-http key's go to every candidate");
    crate::jf::store::settle_sign_in(lookup, None);
    crate::jf::store::forget_everything();
}

/// A lookup the sign-in page abandoned (BACK while connecting; its worker runs on) settles nothing
/// once a newer Connect began: the newer address's headers neither move to the old address's
/// answer nor leave the newer lookup's candidates, and move only when that lookup is answered.
#[test]
fn an_abandoned_sign_in_lookup_never_settles_a_newer_one() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-abandoned-lookup");
    crate::jf::store::forget_everything();
    let header = crate::jf::store::ProxyHeader { name: "CF-Access-Client-Secret".into(), value: "s3cret-value".into(), enabled: true };
    let lines = |o: &crate::catalog::Origin| nj_net::net::proxy_headers::lines_for(o).len();
    let old = crate::jf::address::candidates("old.example.org");
    let new = crate::jf::address::candidates("jf.example.com");
    let key = crate::jf::store::sign_in_key(&new).unwrap();
    crate::jf::store::set_headers(&key, vec![header.clone()]);
    let abandoned = crate::jf::store::trying_sign_in(&old);
    let current = crate::jf::store::trying_sign_in(&new);
    let old_answer = old.iter().find(|o| o.is_tls()).unwrap();
    crate::jf::store::settle_sign_in(abandoned, Some(old_answer));
    assert_eq!(crate::jf::store::headers_for(&old_answer.base()), vec![], "the old address takes nothing");
    assert_eq!(crate::jf::store::headers_for(&key), vec![header.clone()]);
    let alt = new.iter().find(|o| o.port() == 8920).unwrap();
    assert_eq!(lines(alt), 1, "the newer lookup's candidates still carry them");
    crate::jf::store::settle_sign_in(abandoned, None);
    assert_eq!(lines(alt), 1, "nor does an abandoned lookup that found nothing end the newer one");
    crate::jf::store::settle_sign_in(current, Some(alt));
    assert_eq!((crate::jf::store::headers_for(&key), crate::jf::store::headers_for(&alt.base())), (vec![], vec![header]));
    crate::jf::store::forget_everything();
}
