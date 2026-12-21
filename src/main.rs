//! minisearch komut satırı arayüzü.
//!
//! ```text
//! minisearch index <yol>... [--out indeks.bin]
//! minisearch search <sorgu> [--index indeks.bin] [-n 10]
//! minisearch serve [--index indeks.bin] [--addr 127.0.0.1:8000]
//! ```

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use minisearch::{html, Index};

const DEFAULT_INDEX: &str = "indeks.bin";
const DEFAULT_ADDR: &str = "127.0.0.1:8000";

const USAGE: &str = "\
minisearch-rs: sıfırdan yazılmış küçük arama motoru

Kullanım:
  minisearch index <yol>... [--out indeks.bin]
      Klasör (özyinelemeli) ve dosyaları indeksler.
      Desteklenen: .txt .md .rst .html .htm

  minisearch search <sorgu> [--index indeks.bin] [-n 10]
      İndekste BM25 ile arar.

  minisearch serve [--index indeks.bin] [--addr 127.0.0.1:8000]
      Web arayüzünü başlatır (/, /search?q=, /api/search?q=).";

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
        println!("{USAGE}");
        return Ok(());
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

fn cmd_index(args: &[String]) -> Result<(), String> {
    let (paths, options) = parse_args(args, &["--out"])?;
    if paths.is_empty() {
        return Err("indekslenecek en az bir yol verin".into());
    }
    let out = options
        .get("--out")
        .map(String::as_str)
        .unwrap_or(DEFAULT_INDEX);

    let mut files = Vec::new();
    for p in &paths {
        collect_files(Path::new(p), &mut files).map_err(|e| format!("{p}: {e}"))?;
    }

    let mut index = Index::new();
    let mut count = 0usize;
    for file in &files {
        if index_file(&mut index, file).map_err(|e| format!("{}: {e}", file.display()))? {
            count += 1;
        }
    }

    index
        .save(Path::new(out))
        .map_err(|e| format!("{out}: {e}"))?;
    println!("{count} belge indekslendi -> {out}");
    Ok(())
}

fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(path)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|e| e.path());
        for entry in entries {
            collect_files(&entry.path(), out)?;
        }
    } else if path.is_file() {
        out.push(path.to_path_buf());
    } else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "yol bulunamadı"));
    }
    Ok(())
}

/// Dosyayı indeksler. Desteklenmeyen uzantılarda `false` döner.
fn index_file(index: &mut Index, path: &Path) -> io::Result<bool> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let (title, text) = match ext.as_str() {
        "txt" | "md" | "rst" => {
            let raw = String::from_utf8_lossy(&fs::read(path)?).into_owned();
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            (title, raw)
        }
        "html" | "htm" => {
            let raw = String::from_utf8_lossy(&fs::read(path)?).into_owned();
            let page = html::extract(&raw);
            (page.title, page.text)
        }
        _ => return Ok(false),
    };

    let canonical = fs::canonicalize(path)?;
    let id = canonical.display().to_string();
    let url = format!("file://{id}");
    index.add(&id, &title, &url, &text);
    Ok(true)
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
    let index = Index::load(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    minisearch::web::serve(index, addr).map_err(|e| format!("{addr}: {e}"))
}
