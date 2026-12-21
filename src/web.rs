//! Standart kütüphane `TcpListener` ile yazılmış tarayıcı arayüzü.
//!
//! Sayfa: arama kutusu, sonuçlar ve klasör ekleme formu.
//! Uç noktalar:
//! - `GET  /`                arayüz
//! - `GET  /search?q=...`    HTML sonuçlar
//! - `GET  /api/search?q=`   JSON sonuçlar
//! - `POST /index`           `path` alanındaki klasörü indeksler
//!
//! Güvenlik: yalnızca `127.0.0.1` / `localhost` Host başlıklarını kabul eder ve
//! POST isteklerinde Origin'in sunucunun kendisi olmasını şart koşar. Böylece
//! başka bir web sitesi tarayıcınız üzerinden klasör eklemeye çalışamaz.
//!
//! Not: Bu bir üretim sunucusu değildir; her bağlantı tek istek işler.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::index::{Hit, Index};
use crate::ingest;

const READ_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HEADER_LINES: usize = 100;
const MAX_BODY: usize = 64 * 1024;
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";

const PAGE: &str = r#"<!doctype html>
<html lang="tr"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>minisearch</title>
<style>
 body{font-family:system-ui,sans-serif;max-width:760px;margin:2rem auto;padding:0 1rem;color:#222}
 h1{margin:0 0 .2rem} .meta{color:#666;font-size:.9rem;margin:0 0 1rem}
 input[type=search],input[type=text]{width:100%;padding:.6rem;font-size:1rem;box-sizing:border-box;border:1px solid #bbb;border-radius:6px}
 button{padding:.5rem 1rem;font-size:.95rem;border:0;border-radius:6px;background:#2563eb;color:#fff;cursor:pointer;margin-top:.5rem}
 form{margin:.6rem 0}
 details{margin-top:2rem} summary{cursor:pointer;color:#2563eb}
 .msg{background:#eef6ee;border:1px solid #b7d7b7;padding:.6rem .8rem;border-radius:6px;margin:.8rem 0}
 .r{margin:1.1rem 0} .r a{font-size:1.1rem;color:#1a0dab} .u{color:#070;font-size:.8rem;word-break:break-all} .s{color:#444}
</style></head><body>
<h1>minisearch</h1>
<p class="meta">%META%</p>
%MSG%
<form action="/search"><input type="search" name="q" value="%QUERY%" placeholder="Ara..." autofocus><button>Ara</button></form>
%RESULTS%
<details %OPEN%><summary>Klasör ekle</summary>
<form method="post" action="/index"><input type="text" name="path" placeholder="C:\Users\ad\Documents"><button>İndeksle</button></form>
</details>
</body></html>"#;

/// Sunucu ayarları.
pub struct Config {
    /// İndeksin kaydedileceği dosya. Arayüzden eklenen klasörler de buraya yazılır.
    pub index_path: PathBuf,
    /// Dinlenecek adres, örn. `127.0.0.1:8000`.
    pub addr: String,
}

struct State {
    index: Mutex<Index>,
    index_path: PathBuf,
}

/// Sunucuyu başlatır, tarayıcıyı açar ve süresiz çalışır.
pub fn serve(index: Index, config: Config) -> io::Result<()> {
    let listener = TcpListener::bind(&config.addr)?;
    let url = format!("http://{}", config.addr);
    eprintln!(
        "minisearch {url} adresinde çalışıyor. Kapatmak için bu pencereyi kapatın (ya da Ctrl+C)."
    );
    open_in_browser(&url);

    let state = Arc::new(State {
        index: Mutex::new(index),
        index_path: config.index_path,
    });
    let addr = Arc::new(config.addr);
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let state = Arc::clone(&state);
        let addr = Arc::clone(&addr);
        thread::spawn(move || {
            let _ = handle(stream, &state, &addr);
        });
    }
    Ok(())
}

fn lock(state: &State) -> MutexGuard<'_, Index> {
    state.index.lock().unwrap_or_else(|e| e.into_inner())
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: String,
}

fn handle(stream: TcpStream, state: &State, addr: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    let Some(req) = read_request(&mut reader)? else {
        return Ok(());
    };

    // DNS yeniden bağlama saldırılarına karşı: yalnızca yerel Host değerleri.
    let port = addr.rsplit(':').next().unwrap_or("8000");
    let host = header(&req, "host").unwrap_or("");
    if host != addr && host != format!("localhost:{port}") {
        return respond(&mut writer, 403, TEXT, "403 Forbidden");
    }
    // Başka sitelerden gelen form gönderimlerini engelle.
    if req.method == "POST" && header(&req, "origin") != Some(format!("http://{host}").as_str()) {
        return respond(&mut writer, 403, TEXT, "403 Forbidden");
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => {
            let msg = query_param(&req.query, "msg").unwrap_or_default();
            let count = lock(state).len();
            respond(&mut writer, 200, HTML, &render_page(count, "", &[], &msg))
        }
        ("GET", "/search") => {
            let q = query_param(&req.query, "q").unwrap_or_default();
            let page = {
                let index = lock(state);
                render_page(index.len(), &q, &index.search(&q, 20), "")
            };
            respond(&mut writer, 200, HTML, &page)
        }
        ("GET", "/api/search") => {
            let q = query_param(&req.query, "q").unwrap_or_default();
            let limit = query_param(&req.query, "n")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(10)
                .clamp(1, 100);
            let hits = lock(state).search(&q, limit);
            respond(&mut writer, 200, JSON, &hits_to_json(&hits))
        }
        ("POST", "/index") => {
            let raw = form_value(&req.body, "path").unwrap_or_default();
            let path = raw.trim().trim_matches('"');
            let msg = index_folder(state, path);
            redirect(&mut writer, &format!("/?msg={}", percent_encode(&msg)))
        }
        _ => respond(&mut writer, 404, TEXT, "404 Not Found"),
    }
}

/// Klasörü indeksler, indeksi diske kaydeder ve kullanıcıya gösterilecek mesajı döndürür.
fn index_folder(state: &State, path: &str) -> String {
    if path.is_empty() {
        return "Klasör yolu boş.".to_string();
    }
    let mut index = lock(state);
    match ingest::index_path(&mut index, Path::new(path)) {
        Ok(report) => match index.save(&state.index_path) {
            Ok(()) => format!(
                "{} belge eklendi, {} dosya atlandı.",
                report.added, report.skipped
            ),
            Err(e) => format!("İndeks kaydedilemedi: {e}"),
        },
        Err(e) => format!("Klasör okunamadı: {e}"),
    }
}

fn read_request(reader: &mut BufReader<TcpStream>) -> io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();

    let mut headers = Vec::new();
    for _ in 0..MAX_HEADER_LINES {
        let mut raw = String::new();
        if reader.read_line(&mut raw)? == 0 {
            break;
        }
        let raw = raw.trim_end();
        if raw.is_empty() {
            break;
        }
        if let Some((k, v)) = raw.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }

    let length = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_BODY);
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;

    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };
    Ok(Some(Request {
        method,
        path,
        query,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    }))
}

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn respond(w: &mut impl Write, status: u16, content_type: &str, body: &str) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Error",
    };
    write!(
        w,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    w.write_all(body.as_bytes())?;
    w.flush()
}

fn redirect(w: &mut impl Write, location: &str) -> io::Result<()> {
    write!(
        w,
        "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )?;
    w.flush()
}

fn render_page(count: usize, query: &str, hits: &[Hit], msg: &str) -> String {
    let msg_html = if msg.is_empty() {
        String::new()
    } else {
        format!("<div class=\"msg\">{}</div>", html_escape(msg))
    };
    let results = if query.is_empty() {
        String::new()
    } else if hits.is_empty() {
        "<p>Sonuç bulunamadı.</p>".to_string()
    } else {
        render_results(hits)
    };
    PAGE.replace("%META%", &format!("{count} belge indekslendi"))
        .replace("%MSG%", &msg_html)
        .replace("%QUERY%", &html_escape(query))
        .replace("%RESULTS%", &results)
        .replace("%OPEN%", if count == 0 { "open" } else { "" })
}

fn render_results(hits: &[Hit]) -> String {
    hits.iter()
        .map(|h| {
            format!(
                "<div class=\"r\"><a href=\"{}\">{}</a><div class=\"u\">{}</div><div class=\"s\">{}</div></div>",
                html_escape(&h.url),
                html_escape(if h.title.is_empty() { &h.url } else { &h.title }),
                html_escape(&h.url),
                html_escape(&h.snippet),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn hits_to_json(hits: &[Hit]) -> String {
    let items: Vec<String> = hits
        .iter()
        .map(|h| {
            format!(
                "{{\"id\":{},\"title\":{},\"url\":{},\"score\":{},\"snippet\":{}}}",
                json_string(&h.id),
                json_string(&h.title),
                json_string(&h.url),
                h.score,
                json_string(&h.snippet),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Tarayıcıda adresi açar. Başarısız olursa sessizce geçer; adres zaten terminalde yazıyor.
fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// `a=1&b=x+y` biçimindeki dizgiyi çözer.
pub(crate) fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    parse_query(query)
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
}

fn form_value(body: &str, key: &str) -> Option<String> {
    query_param(body, key)
}

/// Yüzde kodlamasını ve `+` boşluğunu çözer.
pub(crate) fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => match (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 3;
                }
                _ => {
                    out.push(b'%');
                    i += 1;
                }
            },
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Metni URL sorgusunda güvenle taşınacak biçime çevirir.
pub(crate) fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_and_plus() {
        assert_eq!(percent_decode("ters+indeks%21"), "ters indeks!");
        assert_eq!(percent_decode("%C4%B0stanbul"), "İstanbul");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn encode_decode_roundtrip() {
        let s = r"C:\Users\pc\Documents & 'x' İ";
        assert_eq!(percent_decode(&percent_encode(s)), s);
    }

    #[test]
    fn parses_query_pairs() {
        let pairs = parse_query("q=bm25+sıralama&n=5");
        assert_eq!(pairs[0], ("q".to_string(), "bm25 sıralama".to_string()));
        assert_eq!(pairs[1], ("n".to_string(), "5".to_string()));
    }

    #[test]
    fn escapes_html_and_json() {
        assert_eq!(
            html_escape("<a href=\"x\">&</a>"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;"
        );
        assert_eq!(json_string("a\"b\\c\n\u{1}"), "\"a\\\"b\\\\c\\n\\u0001\"");
    }
}
