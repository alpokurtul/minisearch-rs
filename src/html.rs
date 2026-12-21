//! Basit HTML ayrıştırıcı: başlık ve görünür metni çıkarır.
//!
//! Tam bir HTML ayrıştırıcı değildir. `<script>`, `<style>`, `<noscript>`
//! ve `<template>` içerikleri atlanır, yorumlar silinir, bazı yaygın
//! karakter referansları çözülür.

/// Ayrıştırılmış sayfa.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub title: String,
    pub text: String,
}

const SKIP_TAGS: &[&str] = &["script", "style", "noscript", "template"];

/// HTML metninden başlık ve görünür metni çıkarır.
pub fn extract(html: &str) -> Page {
    let mut title = String::new();
    let mut text = String::new();
    let mut in_title = false;
    let mut skipping: Option<String> = None;
    let mut rest = html;

    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            push_segment(rest, skipping.is_some(), in_title, &mut title, &mut text);
            break;
        };
        push_segment(
            &rest[..lt],
            skipping.is_some(),
            in_title,
            &mut title,
            &mut text,
        );

        let after = &rest[lt..];
        if after.starts_with("<!--") {
            match after.find("-->") {
                Some(end) => rest = &after[end + 3..],
                None => break,
            }
            continue;
        }
        let Some(gt) = after.find('>') else {
            break;
        };
        rest = &after[gt + 1..];

        let tag = &after[1..gt];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '/')
            .collect::<String>()
            .to_ascii_lowercase();

        match (&skipping, closing) {
            (Some(open), true) if *open == name => skipping = None,
            (Some(_), _) => {}
            (None, false) if SKIP_TAGS.contains(&name.as_str()) => skipping = Some(name.clone()),
            (None, false) if name == "title" => in_title = true,
            (None, true) if name == "title" => in_title = false,
            (None, _) => text.push(' '),
        }
    }

    Page {
        title: normalize_ws(&decode_entities(&title)),
        text: normalize_ws(&decode_entities(&text)),
    }
}

fn push_segment(seg: &str, skipping: bool, in_title: bool, title: &mut String, text: &mut String) {
    if skipping {
        return;
    }
    if in_title {
        title.push_str(seg);
    } else {
        text.push_str(seg);
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_title_and_visible_text() {
        let page = extract(
            "<html><head><title>Merhaba</title><style>p{}</style></head>\
             <body><p>Dünya &amp; uzay</p><!-- gizli --><script>var x=1;</script>sonu</body></html>",
        );
        assert_eq!(page.title, "Merhaba");
        assert_eq!(page.text, "Dünya & uzay sonu");
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(extract("düz metin").text, "düz metin");
    }

    #[test]
    fn unterminated_tag_does_not_panic() {
        let page = extract("<p>başla <b");
        assert_eq!(page.text, "başla");
    }
}
