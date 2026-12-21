//! minisearch komut satırı ve tarayıcı arayüzü.
//!
//! Çift tıklayınca (argüman olmadan) tarayıcıda arayüzü açar.
//!
//! ```text
//! minisearch                                  # arayüzü aç
//! minisearch index <yol>... [--out indeks.bin]
//! minisearch search <sorgu> [--index indeks.bin] [-n 10]
//! minisearch serve [--index indeks.bin] [--addr 127.0.0.1:8000]
//! ```

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;

use minisearch::{ingest, web, Index};

const DEFAULT_INDEX: &str = "indeks.bin";
const DEFAULT_ADDR: &str = "127.0.0.1:8000";

const USAGE: &str = "\
minisearch-rs: sıfırdan yazılmış küçük arama motoru

Kullanım:
  minisearch
      Tarayıcıda arayüzü açar (klasör ekleme ve arama burada).

  minisearch index <yol>... [--out indeks.bin]
      Klasör (özyinelemeli) ve dosyaları indeksler.
      Desteklenen: .txt .md .rst .html .htm

  minisearch search <sorgu> [--index indeks.bin] [-n 10]
      İndekste BM25 ile arar.

  minisearch serve [--index indeks.bin] [--addr 127.0.0.1:8000]
      Tarayıcı arayüzünü başlatır.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("hata: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some((command, rest)) = args.split_first() else {
        // Argümansız çalıştırma (çift tıklama): arayüzü aç.
        return cmd_serve(&[]);
    };
    match command.as_str() {
        "index" => cmd_index(rest),
        "search" => cmd_search(rest),
        "serve" => cmd_serve(rest),
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("bilinmeyen komut: {other}\n\n{USAGE}")),
    }
}

/// Konumsal argümanları ve `--bayrak değer` çiftlerini ayırır.
fn parse_args(
    args: &[String],
    flags: &[&str],
) -> Result<(Vec<String>, HashMap<String, String>), String> {
    let mut positional = Vec::new();
    let mut options = HashMap::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg.starts_with('-') && arg.len() > 1 {
            if !flags.contains(&arg.as_str()) {
                return Err(format!("bilinmeyen seçenek: {arg}"));
            }
            let value = iter
                .next()
                .ok_or_else(|| format!("{arg} seçeneği bir değer istiyor"))?;
            options.insert(arg.clone(), value.clone());
        } else {
            positional.push(arg.clone());
        }
    }
    Ok((positional, options))
}

/// Yüklemek için indeks dosyası varsa okur, yoksa boş indeks döndürür.
fn load_or_new(path: &Path) -> Result<Index, String> {
    if path.exists() {
        Index::load(path).map_err(|e| format!("{}: {e}", path.display()))
    } else {
        Ok(Index::new())
    }
}

fn cmd_index(args: &[String]) -> Result<(), String> {
    let (paths, options) = parse_args(args, &["--out"])?;
    if paths.is_empty() {
        return Err("indekslenecek en az bir yol verin".into());
    }
    let out = options
        .get("--out")
        .map(String::as_str)
        .unwrap_or(DEFAULT_INDEX);

    let mut index = Index::new();
    let (mut added, mut skipped) = (0usize, 0usize);
    for p in &paths {
        let report =
            ingest::index_path(&mut index, Path::new(p)).map_err(|e| format!("{p}: {e}"))?;
        added += report.added;
        skipped += report.skipped;
    }

    index
        .save(Path::new(out))
        .map_err(|e| format!("{out}: {e}"))?;
    println!("{added} belge indekslendi, {skipped} dosya atlandı -> {out}");
    Ok(())
}

fn cmd_search(args: &[String]) -> Result<(), String> {
    let (positional, options) = parse_args(args, &["--index", "-n"])?;
    if positional.is_empty() {
        return Err("bir sorgu verin: minisearch search \"sorgu\"".into());
    }
    let query = positional.join(" ");
    let path = options
        .get("--index")
        .map(String::as_str)
        .unwrap_or(DEFAULT_INDEX);
    let limit = match options.get("-n") {
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| format!("geçersiz -n değeri: {v}"))?,
        None => 10,
    };

    let index = Index::load(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    let hits = index.search(&query, limit);
    if hits.is_empty() {
        println!("Sonuç bulunamadı.");
        return Ok(());
    }
    for (rank, hit) in hits.iter().enumerate() {
        let title = if hit.title.is_empty() {
            &hit.url
        } else {
            &hit.title
        };
        println!("{:>2}. [{:.4}] {}", rank + 1, hit.score, title);
        println!("     {}", hit.url);
        println!("     {}", hit.snippet);
    }
    Ok(())
}

fn cmd_serve(args: &[String]) -> Result<(), String> {
    let (_, options) = parse_args(args, &["--index", "--addr"])?;
    let path = options
        .get("--index")
        .map(String::as_str)
        .unwrap_or(DEFAULT_INDEX);
    let addr = options
        .get("--addr")
        .map(String::as_str)
        .unwrap_or(DEFAULT_ADDR);

    let index_path = Path::new(path);
    let index = load_or_new(index_path)?;
    let config = web::Config {
        index_path: index_path.to_path_buf(),
        addr: addr.to_string(),
    };
    web::serve(index, config).map_err(|e| format!("{addr}: {e}"))
}
