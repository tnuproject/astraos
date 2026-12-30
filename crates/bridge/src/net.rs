//! Fetching a file, over a closed line (https), and nothing else: no cookies, no names, nothing about this computer.
use crate::{e, Res};
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

trait Two: Read + Write {} impl<T: Read + Write> Two for T {}
/// "https://a.b:1/c" is (a.b, 1, /c, closed). Open lines are for this computer only, to try things out.
fn parts(u: &str) -> Option<(String, u16, String, bool)> { let (tls, r) = u.strip_prefix("https://").map(|r| (true, r)).or_else(|| u.strip_prefix("http://").map(|r| (false, r)))?; let (h, p) = r.find('/').map_or((r, "/"), |i| r.split_at(i)); let (h, n) = match h.rsplit_once(':') { Some((h, n)) => (h, n.parse().ok()?), None => (h, if tls { 443 } else { 80 }) }; (tls || matches!(h, "localhost" | "127.0.0.1")).then(|| (h.into(), n, p.split('#').next().unwrap_or("/").into(), tls)) }
fn dial(h: &str, n: u16, tls: bool) -> Res<Box<dyn Two>> {
    let mut s = None; for a in (h, n).to_socket_addrs().map_err(|_| "there is no network, or no such server")? { if let Ok(x) = TcpStream::connect_timeout(&a, Duration::from_secs(8)) { s = Some(x); break; } } let s = s.ok_or("the server does not answer")?; let t = Some(Duration::from_secs(45)); let _ = (s.set_read_timeout(t), s.set_write_timeout(t)); if !tls { return Ok(Box::new(s)); }
    let r = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }; #[allow(deprecated)] // (ring is the one that builds everywhere)
    let c = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().map_err(e)?.with_root_certificates(r).with_no_client_auth();
    Ok(Box::new(StreamOwned::new(ClientConnection::new(Arc::new(c), ServerName::try_from(h.to_string()).map_err(e)?).map_err(e)?, s)))
}
/// Fetches it into `to`; `far` hears how many bytes came of how many, and may stop it.
pub fn get(url: &str, to: &mut dyn Write, far: &mut dyn FnMut(u64, u64) -> bool) -> Res<u64> {
    let mut u = url.to_string(); for _ in 0..6 {
        let (h, n, p, tls) = parts(&u).ok_or("not a place to fetch from")?; if p.chars().any(|c| c.is_ascii_control() || c == ' ') { return Err("not a place to fetch from".into()); }
        let mut s = dial(&h, n, tls)?; s.write_all(format!("GET {p} HTTP/1.1\r\nHost: {h}\r\nUser-Agent: astraify\r\nAccept: */*\r\nConnection: close\r\n\r\n").as_bytes()).and_then(|_| s.flush()).map_err(e)?; let mut r = BufReader::with_capacity(1 << 16, s);
        let mut line = || -> Res<String> { let mut l = vec![]; (&mut r).take(16384).read_until(b'\n', &mut l).map_err(e)?; Ok(String::from_utf8_lossy(&l).trim_end().into()) }; let code: u16 = line()?.split(' ').nth(1).and_then(|c| c.parse().ok()).ok_or("the server speaks strangely")?;
        let (mut size, mut go, mut bits) = (None, None, false); for _ in 0..100 { let l = line()?; if l.is_empty() { break; } let Some((k, v)) = l.split_once(':') else { continue }; let v = v.trim(); match k.to_lowercase().as_str() { "content-length" => size = v.parse::<u64>().ok(), "location" => go = Some(v.to_string()), "transfer-encoding" => bits = v.eq_ignore_ascii_case("chunked"), _ => {} } }
        if (300..400).contains(&code) { let g = go.ok_or("the server speaks strangely")?; u = if g.starts_with('/') { format!("{}://{h}:{n}{g}", if tls { "https" } else { "http" }) } else { g }; continue; } if code == 404 { return Err("it is not there".into()); } if code != 200 { return Err(format!("the server says {code}")); }
        let mut b = vec![0; 1 << 16]; let mut done = 0u64; let all = size.unwrap_or(0); let mut some = |r: &mut dyn Read, mut left: Option<u64>| -> Res<()> { while left != Some(0) { let k = left.map_or(b.len(), |l| (b.len() as u64).min(l) as usize); let k = match r.read(&mut b[..k]) { Ok(k) => k, Err(x) if left.is_none() && x.kind() == std::io::ErrorKind::UnexpectedEof => 0, Err(x) => return Err(e(x)) }; if k == 0 { return if left.is_some() { Err("the line broke off".into()) } else { Ok(()) }; } to.write_all(&b[..k]).map_err(e)?; done += k as u64; left = left.map(|l| l - k as u64); if !far(done, all) { return Err("stopped".into()); } } Ok(()) };
        if bits { loop { let mut l = vec![]; (&mut r).take(64).read_until(b'\n', &mut l).map_err(e)?; let n = u64::from_str_radix(String::from_utf8_lossy(&l).trim().split(';').next().unwrap_or(""), 16).map_err(|_| "the line broke off")?; if n == 0 { break; } some(&mut r, Some(n))?; let mut x = [0; 2]; r.read_exact(&mut x).map_err(e)?; } } else { some(&mut r, size)?; }
        return Ok(done);
    } Err("the server sends one round and round".into())
}
#[cfg(test)]
mod tests { use super::*;
    fn serve(says: Vec<&'static str>) -> String { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = format!("http://127.0.0.1:{}/x", l.local_addr().unwrap().port()); std::thread::spawn(move || for s in says { let (mut c, _) = l.accept().unwrap(); let mut b = [0; 2048]; let _ = c.read(&mut b); c.write_all(s.as_bytes()).unwrap(); }); a }
    #[test] fn it_comes_whole_or_not_at_all() {
        let one = |v| { let mut o = vec![]; get(&serve(v), &mut o, &mut |_, _| true).map(|_| String::from_utf8(o).unwrap()) }; assert_eq!(one(vec!["HTTP/1.1 302 x\r\nLocation: /y\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello"]).unwrap(), "hello"); assert_eq!(one(vec!["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n"]).unwrap(), "abcde");
        assert!(one(vec!["HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhello"]).is_err() && one(vec!["HTTP/1.1 404 no\r\n\r\n"]).is_err()); assert!(parts("http://example.com/x").is_none() && parts("ftp://a").is_none()); assert_eq!(parts("https://a.b/c?d").unwrap(), ("a.b".into(), 443, "/c?d".into(), true));
    }
}
