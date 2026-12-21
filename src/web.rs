//! Standart kütüphane `TcpListener` ile yazılmış küçük bir HTTP arayüzü.
//!
//! Uç noktalar:
//! - `GET /`               arama formu
//! - `GET /search?q=...`   HTML sonuç sayfası
//! - `GET /api/search?q=`  JSON sonuçlar
//!
//! Not: Bu bir üretim sunucusu değildir; HTTP/1.1 yalnızca temel düzeyde
//! ele alınır, her bağlantı tek istek işler ve bağlantı kapanır.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::index::{Hit, Index};

const READ_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HEADER_LINES: usize = 100;

const PAGE: &str = r#"<!doctype html>
<html lang="tr"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>minisearch-rs</title>
<style>
 body{font-family:system-ui,sans-serif;max-width:720px;margin:2rem auto;padding:0 1rem;color:#222}
 input[type=search]{width:100%;padding:.6rem;font-size:1.1rem;box-sizing:border-box}
 .r{margin:1.2rem 0} .r a{font-size:1.1rem} .u{color:#070;font-size:.85rem} .s{color:#555}
</style></head><body>
<h1>minisearch-rs</h1>
<form action="/search"><input type="search" name="q" value="%QUERY%" autofocus></form>
%RESULTS%
</body></html>"#;

/// `addr` adresinde (örn. `127.0.0.1:8000`) sunucuyu başlatır ve süresiz çalışır.
pub fn serve(index: Index, addr: &str) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    eprintln!("minisearch-rs http://{addr} adresinde çalışıyor (çıkmak için Ctrl+C)");
    let index = Arc::new(index);
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let index = Arc::clone(&index);
        thread::spawn(move || {
            let _ = handle(stream, &index);
        });
    }
    Ok(())
}

fn handle(mut stream: TcpStream, index: &Index) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);

    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    for _ in 0..MAX_HEADER_LINES {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" || header == "\n" {
            break;
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    if method != "GET" {
        return respond(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            "405 Method Not Allowed",
        );
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let params = parse_query(query);
    let q = params
        .iter()
        .find(|(k, _)| k == "q")
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    let limit = params
        .iter()
        .find(|(k, _)| k == "n")
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(10)
        .clamp(1, 100);

    match path {
        "/" => respond(
            &mut stream,
            200,
            HTML,
            &PAGE.replace("%QUERY%", "").replace("%RESULTS%", ""),
        ),
        "/search" => {
            let hits = index.search(q, limit);
            let body = PAGE
                .replace("%QUERY%", &html_escape(q))
                .replace("%RESULTS%", &render_results(&hits, q));
            respond(&mut stream, 200, HTML, &body)
        }
        "/api/search" => {
            let hits = index.search(q, limit);
            respond(&mut stream, 200, JSON, &hits_to_json(&hits))
        }
        _ => respond(
            &mut stream,
            404,
            "text/plain; charset=utf-8",
            "404 Not Found",
        ),
    }
}

const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json; charset=utf-8";

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &str) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

fn render_results(hits: &[Hit], query: &str) -> String {
    if query.is_empty() {
        return String::new();
    }
    if hits.is_empty() {
        return "<p>Sonuç bulunamadı.</p>".to_string();
    }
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

/// `a=1&b=x+y` biçimindeki sorgu dizgisini çözer.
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
