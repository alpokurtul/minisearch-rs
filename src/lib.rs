//! minisearch: sıfırdan yazılmış, bağımlılıksız küçük bir arama motoru.
//!
//! Bileşenler:
//! - [`tokenizer`]: Türkçe'ye duyarlı metin ayrıştırma ve durak kelimeler
//! - [`index`]: ters indeks, BM25 sıralaması ve ikili dosya biçimiyle kalıcılık
//! - [`ingest`]: dosya ve klasörleri okunamayan öğeleri atlayarak indeksleme
//! - [`html`]: HTML'den başlık ve görünür metin çıkarma
//! - [`web`]: standart kütüphane ile yazılmış küçük bir HTTP arayüzü

pub mod html;
pub mod index;
pub mod ingest;
pub mod tokenizer;
pub mod web;

pub use index::{Hit, Index};
