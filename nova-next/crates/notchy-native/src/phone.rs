//! Photos, files and text from the phone's browser, over the home's own network: one small page at
//! an address only the QR code tells, served while it is asked for and to the first phone alone.
// shortcut: plain http, so whoever listens in on the same Wi-Fi could read it; a browser takes no
// certificate made at home without a warning
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};

use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

use crate::lists::Kind;

const PAGE: &str = include_str!("phone.html");
const AT_ONCE: usize = 8;
const MAX_HEAD: u64 = 16 << 10;
const MAX_TEXT: u64 = 1 << 20;

pub enum News {
    /// the phone opened the page
    Joined,
    Text(String),
    File(PathBuf, u64),
}

pub struct Server {
    pub url: String,
    at: SocketAddr,
    stop: Arc<AtomicBool>,
    busy: Arc<AtomicUsize>,
}
impl Server {
    pub fn start(ip: IpAddr, dir: PathBuf, tell: impl Fn(News) + Send + Sync + 'static) -> io::Result<Server> {
        std::fs::create_dir_all(&dir)?;
        let mut key = [0u8; 8];
        unsafe { BCryptGenRandom(None, &mut key, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(io::Error::other)?;
        let key = format!("{:016x}", u64::from_ne_bytes(key));
        let ears = TcpListener::bind((ip, 0))?;
        let at = ears.local_addr()?;
        let (stop, busy) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let (told, count, url) = (stop.clone(), busy.clone(), format!("http://{at}/{key}"));
        let one = Arc::new((key, dir, Mutex::new(None), tell));
        std::thread::spawn(move || {
            for c in ears.incoming() {
                if told.load(SeqCst) {
                    return;
                }
                let Ok(c) = c else { continue };
                if count.load(SeqCst) >= AT_ONCE {
                    continue;
                }
                count.fetch_add(1, SeqCst);
                let (one, count) = (one.clone(), count.clone());
                std::thread::spawn(move || {
                    let _ = serve(&c, &one.0, &one.1, &one.2, &one.3);
                    count.fetch_sub(1, SeqCst);
                });
            }
        });
        Ok(Server { url, at, stop, busy })
    }
    /// Something is on its way.
    pub fn busy(&self) -> bool {
        self.busy.load(SeqCst) > 0
    }
}
impl Drop for Server {
    /// What is on its way still arrives.
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        // wakes the thread that waits for the next one
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_millis(200));
    }
}

/// This computer's address in the home's network (nothing is sent to find it).
// shortcut: the network the internet comes through; with a VPN on that may be the wrong one
pub fn address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|a| matches!(a, IpAddr::V4(a) if a.is_private()))
}

fn serve(c: &TcpStream, key: &str, dir: &Path, owner: &Mutex<Option<IpAddr>>, tell: &impl Fn(News)) -> io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(30)))?;
    c.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut r = BufReader::new(c.take(MAX_HEAD));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut words = line.split(' ');
    let (how, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let mut long = None;
    loop {
        let mut l = String::new();
        if r.read_line(&mut l)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let l = l.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("content-length")) {
            let _ = k;
            long = v.trim().parse::<u64>().ok();
        }
    }
    let Some(rest) = path.strip_prefix('/').and_then(|p| p.strip_prefix(key)) else {
        return answer(c, "404 Not Found", "Nothing here.");
    };
    let from = c.peer_addr()?.ip();
    let (mine, new) = {
        let mut o = owner.lock().unwrap();
        let new = o.is_none();
        (*o.get_or_insert(from) == from, new)
    };
    if !mine {
        return answer(c, "403 Forbidden", "This code was already used. Press From phone in Notchy for a new one.");
    }
    if new {
        tell(News::Joined);
    }
    if how == "GET" && rest.is_empty() {
        return answer(c, "200 OK", PAGE);
    }
    let Some(long) = long.filter(|_| how == "POST") else {
        return answer(c, "400 Bad Request", "");
    };
    r.get_mut().set_limit(u64::MAX);
    if rest == "/text" {
        if long > MAX_TEXT {
            return answer(c, "413 Content Too Large", "");
        }
        let mut b = vec![0; long as usize];
        r.read_exact(&mut b)?;
        tell(News::Text(String::from_utf8_lossy(&b).into_owned()));
        return answer(c, "200 OK", "");
    }
    let Some(name) = rest.strip_prefix("/file?n=") else {
        return answer(c, "404 Not Found", "");
    };
    let (to, mut f) = new_file(dir, &clean(&decode(name)))?;
    let done = io::copy(&mut r.take(long), &mut f).is_ok_and(|n| n == long) && f.sync_all().is_ok();
    drop(f);
    if !done {
        // cut off, or the disk is full: half a file is no use
        let _ = std::fs::remove_file(&to);
        return answer(c, "500 Internal Server Error", "");
    }
    // as a browser marks what it downloads: Windows asks before such a program runs
    let mut mark = to.clone().into_os_string();
    mark.push(":Zone.Identifier");
    let _ = std::fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
    tell(News::File(to, long));
    answer(c, "200 OK", "")
}

fn answer(mut c: &TcpStream, status: &str, body: &str) -> io::Result<()> {
    let kind = if body.starts_with("<!") { "text/html" } else { "text/plain" };
    write!(
        c,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'\r\n\r\n{body}",
        body.len()
    )
}

/// %D8%A7 to its letter.
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The phone's name for a file as one Windows takes, and no way out of the folder.
fn clean(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
    // the last ones turn the reading around, to make an .exe look like a picture
    let odd = |c: char| c.is_control() || "<>:\"|?*".contains(c) || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let name: String = name.chars().map(|c| if odd(c) { '_' } else { c }).collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    let (stem, end) = name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && e.chars().count() <= 16).unwrap_or((name, ""));
    let stem: String = stem.chars().take(100).collect();
    let first = stem.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let port = first.strip_prefix("COM").or(first.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1);
    let held = port || ["", "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&first.as_str());
    let stem = if stem.is_empty() { "file".into() } else if held { format!("_{stem}") } else { stem };
    if end.is_empty() { stem } else { format!("{stem}.{end}") }
}

/// Never over another: "name (2).jpg".
fn new_file(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    for i in 1.. {
        let to = dir.join(if i == 1 { name.into() } else { format!("{stem} ({i}){end}") });
        match File::create_new(&to) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            r => return r.map(|f| (to, f)),
        }
    }
    unreachable!()
}

pub fn kind(file: &Path) -> Kind {
    match file.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "avif" | "bmp" => Kind::Photo,
        "mp4" | "mov" | "m4v" | "3gp" | "mkv" | "webm" | "avi" => Kind::Video,
        _ => Kind::File,
    }
}

pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    match bytes {
        0..=999 => format!("{bytes} bytes"),
        1_000..=999_999 => format!("{:.0} KB", b / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} MB", b / 1e6),
        _ => format!("{:.1} GB", b / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn names() {
        for (theirs, ours) in [("../../a\\b.txt", "b.txt"), ("a:b?.jpg", "a_b_.jpg"), ("nul.txt", "_nul.txt"), ("COM1", "_COM1"), ("..", "file"), ("", "file"), (" x. ", "x"), ("a\u{202e}gpj.exe", "a_gpj.exe"), ("صورة.jpg", "صورة.jpg"), (".env", "_.env")] {
            assert_eq!(clean(theirs), ours);
        }
        assert_eq!(clean(&format!("{}.jpg", "a".repeat(400))).len(), 104);
        assert_eq!(decode("%D8%A7%20b%2"), "ا b%2");
    }

    /// The phone's side of it, on this computer alone.
    #[test]
    fn from_a_phone() {
        let dir = std::env::temp_dir().join(format!("notchy-phone-{}", std::process::id()));
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let s = Server::start([127, 0, 0, 1].into(), dir.clone(), move |n| tx.lock().unwrap().send(n).unwrap()).unwrap();
        let key = s.url.rsplit_once('/').unwrap().1.to_string();
        let ask = |head: String, body: &[u8], from: [u8; 4]| {
            // another address of this computer is another phone
            let c = other(from, s.at);
            (&c).write_all(head.as_bytes()).unwrap();
            (&c).write_all(body).unwrap();
            let _ = c.shutdown(std::net::Shutdown::Write);
            let mut out = String::new();
            let _ = (&c).read_to_string(&mut out);
            out
        };
        let me = [127, 0, 0, 1];
        assert!(ask("GET / HTTP/1.1\r\n\r\n".into(), b"", me).starts_with("HTTP/1.1 404"));
        assert!(ask("GET /0000000000000000 HTTP/1.1\r\n\r\n".into(), b"", me).starts_with("HTTP/1.1 404"));
        assert!(rx.try_recv().is_err());
        assert!(ask(format!("GET /{key} HTTP/1.1\r\nHost: x\r\n\r\n"), b"", me).contains("<!doctype html>"));
        assert!(matches!(rx.recv().unwrap(), News::Joined));
        assert!(ask(format!("GET /{key} HTTP/1.1\r\n\r\n"), b"", [127, 0, 0, 2]).starts_with("HTTP/1.1 403"));
        let post = |what: &str, long: usize| format!("POST /{key}/{what} HTTP/1.1\r\ncontent-length: {long}\r\n\r\n");
        assert!(ask(post("text", 9), "سلام!".as_bytes(), me).starts_with("HTTP/1.1 200"));
        assert!(matches!(rx.recv().unwrap(), News::Text(t) if t == "سلام!"));
        let photo = vec![7u8; 300_000];
        for name in ["a b.jpg", "a b (2).jpg"] {
            assert!(ask(post("file?n=..%2Fa%20b.jpg", photo.len()), &photo, me).starts_with("HTTP/1.1 200"));
            let News::File(f, long) = rx.recv().unwrap() else { panic!() };
            assert_eq!((f.clone(), long, std::fs::read(&f).unwrap() == photo), (dir.join(name), 300_000, true));
        }
        // cut off half way, and text without end
        ask(post("file?n=cut.jpg", photo.len() + 1), &photo, me);
        assert!(!dir.join("cut.jpg").exists());
        assert!(ask(post("text", 2 << 20), b"", me).starts_with("HTTP/1.1 413"));
        let at = s.at;
        drop(s);
        std::thread::sleep(Duration::from_millis(300));
        assert!(TcpStream::connect_timeout(&at, Duration::from_millis(500)).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn other(from: [u8; 4], to: SocketAddr) -> TcpStream {
        use windows::Win32::Networking::WinSock::*;
        use std::os::windows::io::FromRawSocket;
        if from == [127, 0, 0, 1] {
            return TcpStream::connect(to).unwrap();
        }
        let ip = |a: [u8; 4], port: u16| SOCKADDR_IN { sin_family: AF_INET, sin_port: port.to_be(), sin_addr: IN_ADDR { S_un: IN_ADDR_0 { S_addr: u32::from_ne_bytes(a) } }, ..Default::default() };
        unsafe {
            let s = socket(AF_INET.0 as i32, SOCK_STREAM, 0).unwrap();
            let size = std::mem::size_of::<SOCKADDR_IN>() as i32;
            assert_eq!(bind(s, &ip(from, 0) as *const _ as _, size), 0);
            assert_eq!(connect(s, &ip([127, 0, 0, 1], to.port()) as *const _ as _, size), 0);
            TcpStream::from_raw_socket(s.0 as _)
        }
    }
}
