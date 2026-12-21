//! Metni arama terimlerine (token) ayırır.
//!
//! - Harf veya rakam dizileri terim olur; diğer karakterler ayırıcıdır.
//! - Küçük harfe çevirme Türkçe'ye duyarlıdır: `İ` → `i`.
//! - Türkçe ve İngilizce durak kelimeler atılır.
//!
//! Not: Noktasız `I` → `ı` dönüşümü ve kök bulma (stemming) bu sürümde yoktur.

use std::collections::HashSet;
use std::sync::OnceLock;

const STOPWORDS: &[&str] = &[
    // Türkçe
    "acaba", "ama", "ancak", "bir", "bu", "da", "daha", "de", "diye", "en", "gibi", "hem", "için",
    "ile", "ise", "ki", "mi", "mı", "mu", "mü", "ne", "o", "şu", "ve", "veya", "ya", "yani",
    // İngilizce
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "has", "have", "in", "is", "it",
    "its", "of", "on", "or", "that", "the", "this", "to", "was", "were", "will", "with",
];

fn stopwords() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| STOPWORDS.iter().copied().collect())
}

/// Bir terim durak kelime mi?
pub fn is_stopword(term: &str) -> bool {
    stopwords().contains(term)
}

/// Metni terimlere ayırır; durak kelimeleri atar.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            push_folded(c, &mut current);
        } else {
            flush(&mut current, &mut terms);
        }
    }
    flush(&mut current, &mut terms);
    terms
}

fn push_folded(c: char, out: &mut String) {
    if c == 'İ' {
        out.push('i');
    } else {
        out.extend(c.to_lowercase());
    }
}

fn flush(current: &mut String, terms: &mut Vec<String>) {
    if !current.is_empty() {
        if !is_stopword(current) {
            terms.push(current.clone());
        }
        current.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_dotted_capital_i() {
        assert_eq!(tokenize("İSTANBUL"), vec!["istanbul"]);
    }

    #[test]
    fn drops_stopwords() {
        assert_eq!(tokenize("bu bir arama motoru"), vec!["arama", "motoru"]);
    }

    #[test]
    fn splits_on_punctuation() {
        assert_eq!(tokenize("bm25, tf-idf!"), vec!["bm25", "tf", "idf"]);
    }

    #[test]
    fn empty_and_stopword_only() {
        assert!(tokenize("").is_empty());
        assert!(tokenize("ve ile the").is_empty());
    }
}
