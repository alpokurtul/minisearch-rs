//! Ters indeks (inverted index), BM25 sıralaması ve ikili dosya biçimi.
//!
//! İkili dosya biçimi (little-endian):
//! `"MSRS"` | sürüm u32 | k1 f64 | b f64 | belge sayısı u32 |
//! belgeler (id, title, url, text: u32 uzunluklu UTF-8 dize; length u32) |
//! terim sayısı u32 | terimler (terim dizesi, gönderim sayısı u32, [doc u32, tf u32]*)

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use crate::tokenizer::tokenize;

const MAGIC: &[u8; 4] = b"MSRS";
const VERSION: u32 = 1;
const MAX_STRING_LEN: u32 = 64 * 1024 * 1024;
const SNIPPET_WORDS: usize = 24;

/// İndekslenmiş bir belge.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub id: String,
    pub title: String,
    pub url: String,
    pub text: String,
    /// Belgedeki terim sayısı (BM25 belge uzunluğu).
    pub length: u32,
}

/// Bir terimin belgedeki gönderimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Posting {
    doc: u32,
    tf: u32,
}

/// Arama sonucu.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub url: String,
    pub score: f64,
    pub snippet: String,
}

/// Terim → gönderim listesi eşlemesi tutan BM25 arama indeksi.
#[derive(Debug, Clone)]
pub struct Index {
    k1: f64,
    b: f64,
    docs: Vec<Document>,
    ids: HashMap<String, u32>,
    postings: HashMap<String, Vec<Posting>>,
    total_len: u64,
}

impl Default for Index {
    fn default() -> Self {
        Self::with_params(1.5, 0.75)
    }
}

impl Index {
    /// Varsayılan BM25 parametreleriyle (k1 = 1.5, b = 0.75) boş indeks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Verilen BM25 parametreleriyle boş indeks.
    pub fn with_params(k1: f64, b: f64) -> Self {
        Self {
            k1,
            b,
            docs: Vec::new(),
            ids: HashMap::new(),
            postings: HashMap::new(),
            total_len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    pub fn documents(&self) -> &[Document] {
        &self.docs
    }

    /// Belge ekler. Aynı `id` zaten varsa hiçbir şey yapmaz ve `false` döner.
    pub fn add(&mut self, id: &str, title: &str, url: &str, text: &str) -> bool {
        if self.ids.contains_key(id) {
            return false;
        }

        let tokens = tokenize(&format!("{title} {text}"));
        let length = tokens.len() as u32;
        let mut freqs: HashMap<&str, u32> = HashMap::new();
        for token in &tokens {
            *freqs.entry(token.as_str()).or_insert(0) += 1;
        }

        let doc_idx = self.docs.len() as u32;
        for (term, tf) in freqs {
            self.postings
                .entry(term.to_string())
                .or_default()
                .push(Posting { doc: doc_idx, tf });
        }

        self.total_len += u64::from(length);
        self.ids.insert(id.to_string(), doc_idx);
        self.docs.push(Document {
            id: id.to_string(),
            title: title.to_string(),
            url: url.to_string(),
            text: text.to_string(),
            length,
        });
        true
    }

    /// Sorguya en uygun `limit` belgeyi BM25 puanına göre döndürür.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let mut terms = tokenize(query);
        terms.sort();
        terms.dedup();
        if terms.is_empty() || self.docs.is_empty() || limit == 0 {
            return Vec::new();
        }

        let n = self.docs.len() as f64;
        let avgdl = (self.total_len as f64 / n).max(1.0);
        let mut scores: HashMap<u32, f64> = HashMap::new();

        for term in &terms {
            let Some(plist) = self.postings.get(term) else {
                continue;
            };
            let df = plist.len() as f64;
            let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
            for p in plist {
                let tf = f64::from(p.tf);
                let dl = f64::from(self.docs[p.doc as usize].length);
                let norm = tf + self.k1 * (1.0 - self.b + self.b * dl / avgdl);
                *scores.entry(p.doc).or_insert(0.0) += idf * tf * (self.k1 + 1.0) / norm;
            }
        }

        let mut ranked: Vec<(u32, f64)> = scores.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        ranked.truncate(limit);

        ranked
            .into_iter()
            .map(|(doc, score)| {
                let d = &self.docs[doc as usize];
                Hit {
                    id: d.id.clone(),
                    title: d.title.clone(),
                    url: d.url.clone(),
                    score: (score * 10_000.0).round() / 10_000.0,
                    snippet: snippet(&d.text, &terms),
                }
            })
            .collect()
    }

    /// İndeksi ikili dosyaya yazar.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut w = BufWriter::new(File::create(path)?);
        w.write_all(MAGIC)?;
        write_u32(&mut w, VERSION)?;
        w.write_all(&self.k1.to_le_bytes())?;
        w.write_all(&self.b.to_le_bytes())?;

        write_u32(&mut w, self.docs.len() as u32)?;
        for d in &self.docs {
            write_str(&mut w, &d.id)?;
            write_str(&mut w, &d.title)?;
            write_str(&mut w, &d.url)?;
            write_str(&mut w, &d.text)?;
            write_u32(&mut w, d.length)?;
        }

        write_u32(&mut w, self.postings.len() as u32)?;
        for (term, plist) in &self.postings {
            write_str(&mut w, term)?;
            write_u32(&mut w, plist.len() as u32)?;
            for p in plist {
                write_u32(&mut w, p.doc)?;
                write_u32(&mut w, p.tf)?;
            }
        }
        w.flush()
    }

    /// İkili dosyadan indeksi yükler.
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut r = BufReader::new(File::open(path)?);

        let mut magic = [0u8; 4];
        r.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(invalid("geçersiz indeks dosyası (sihirli bayt eşleşmiyor)"));
        }
        let version = read_u32(&mut r)?;
        if version != VERSION {
            return Err(invalid(&format!("desteklenmeyen indeks sürümü: {version}")));
        }
        let k1 = read_f64(&mut r)?;
        let b = read_f64(&mut r)?;
        let mut index = Self::with_params(k1, b);

        let ndocs = read_u32(&mut r)?;
        for _ in 0..ndocs {
            let id = read_str(&mut r)?;
            let title = read_str(&mut r)?;
            let url = read_str(&mut r)?;
            let text = read_str(&mut r)?;
            let length = read_u32(&mut r)?;
            index.total_len += u64::from(length);
            index.ids.insert(id.clone(), index.docs.len() as u32);
            index.docs.push(Document {
                id,
                title,
                url,
                text,
                length,
            });
        }

        let nterms = read_u32(&mut r)?;
        for _ in 0..nterms {
            let term = read_str(&mut r)?;
            let count = read_u32(&mut r)?;
            let mut plist = Vec::with_capacity(count.min(1 << 16) as usize);
            for _ in 0..count {
                let doc = read_u32(&mut r)?;
                let tf = read_u32(&mut r)?;
                if doc >= ndocs {
                    return Err(invalid("indeks bozuk: belge kimliği aralık dışında"));
                }
                plist.push(Posting { doc, tf });
            }
            index.postings.insert(term, plist);
        }
        Ok(index)
    }
}

/// Sorgu terimlerinden birinin geçtiği yerin etrafını kısa bir alıntı olarak verir.
fn snippet(text: &str, terms: &[String]) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    let hit = words
        .iter()
        .position(|w| tokenize(w).iter().any(|t| terms.contains(t)))
        .unwrap_or(0);
    let start = hit.saturating_sub(SNIPPET_WORDS / 3);
    let end = (start + SNIPPET_WORDS).min(words.len());

    let mut out = String::new();
    if start > 0 {
        out.push_str("… ");
    }
    out.push_str(&words[start..end].join(" "));
    if end < words.len() {
        out.push_str(" …");
    }
    out
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_str<W: Write>(w: &mut W, s: &str) -> io::Result<()> {
    write_u32(w, s.len() as u32)?;
    w.write_all(s.as_bytes())
}

fn read_u32<R: Read>(r: &mut R) -> io::Result<u32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

fn read_f64<R: Read>(r: &mut R) -> io::Result<f64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf)?;
    Ok(f64::from_le_bytes(buf))
}

fn read_str<R: Read>(r: &mut R) -> io::Result<String> {
    let len = read_u32(r)?;
    if len > MAX_STRING_LEN {
        return Err(invalid("indeks bozuk: dize uzunluğu çok büyük"));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| invalid("indeks bozuk: geçersiz UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Index {
        let mut idx = Index::new();
        idx.add(
            "a",
            "Python",
            "u/a",
            "Python ile arama motoru yazmak eğlencelidir",
        );
        idx.add(
            "b",
            "Hayvanlar",
            "u/b",
            "Kediler ve köpekler evcil hayvandır",
        );
        idx.add(
            "c",
            "Arama",
            "u/c",
            "Arama motoru ters indeks kullanır. Arama motoru BM25 ile sıralar.",
        );
        idx
    }

    #[test]
    fn relevant_document_ranks_first() {
        let hits = sample().search("ters indeks", 10);
        assert_eq!(hits[0].id, "c");
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn no_match_and_empty_query() {
        let idx = sample();
        assert!(idx.search("uzay roketi", 10).is_empty());
        assert!(idx.search("bu ve", 10).is_empty());
        assert!(idx.search("arama", 0).is_empty());
    }

    #[test]
    fn limit_is_respected() {
        assert!(sample().search("arama motoru", 1).len() <= 1);
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let mut idx = sample();
        assert!(!idx.add("b", "Yeni", "u/yeni", "roket"));
        assert_eq!(idx.len(), 3);
        assert!(idx.search("roket", 10).is_empty());
    }

    #[test]
    fn snippet_contains_query_term() {
        let hit = &sample().search("kediler", 10)[0];
        assert!(hit.snippet.contains("Kediler"));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let path = std::env::temp_dir().join(format!("msrs-test-{}.bin", std::process::id()));
        let idx = sample();
        idx.save(&path).unwrap();
        let loaded = Index::load(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(loaded.len(), 3);
        let before: Vec<String> = idx
            .search("arama motoru", 10)
            .into_iter()
            .map(|h| h.id)
            .collect();
        let after: Vec<String> = loaded
            .search("arama motoru", 10)
            .into_iter()
            .map(|h| h.id)
            .collect();
        assert_eq!(before, after);
    }

    #[test]
    fn rejects_garbage_file() {
        let path = std::env::temp_dir().join(format!("msrs-garbage-{}.bin", std::process::id()));
        std::fs::write(&path, b"bu bir indeks degil").unwrap();
        let result = Index::load(&path);
        std::fs::remove_file(&path).ok();
        assert!(result.is_err());
    }
}
