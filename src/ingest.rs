//! Dosya ve klasörleri indekse ekler.
//!
//! Erişilemeyen dosya ya da klasörler işlemi durdurmaz; atlanır ve raporda sayılır.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::html;
use crate::index::Index;

/// Bir indeksleme işleminin özeti.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    /// İndekse eklenen belge sayısı.
    pub added: usize,
    /// Okunamadığı için atlanan dosya/klasör sayısı.
    pub skipped: usize,
}

/// `root` bir dosya ya da klasör olabilir; klasörler özyinelemeli taranır.
/// `root` hiç yoksa hata döner; alt öğelerdeki hatalar yalnızca sayılır.
pub fn index_path(index: &mut Index, root: &Path) -> io::Result<Report> {
    // Kökün varlığını ilk adımda kontrol ederiz ki yanlış yol açıkça bildirilsin.
    fs::metadata(root)?;

    let mut report = Report::default();
    let mut files = Vec::new();
    collect(root, &mut files, &mut report);

    for file in files {
        match index_file(index, &file) {
            Ok(true) => report.added += 1,
            Ok(false) => {}
            Err(_) => report.skipped += 1,
        }
    }
    Ok(report)
}

fn collect(path: &Path, out: &mut Vec<PathBuf>, report: &mut Report) {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) => {
            report.skipped += 1;
            return;
        }
    };

    if meta.is_dir() {
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(_) => {
                report.skipped += 1;
                return;
            }
        };
        let mut children: Vec<PathBuf> = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => children.push(entry.path()),
                Err(_) => report.skipped += 1,
            }
        }
        children.sort();
        for child in children {
            collect(&child, out, report);
        }
    } else if meta.is_file() {
        out.push(path.to_path_buf());
    }
}

/// Dosyayı indeksler. Desteklenmeyen uzantılarda `Ok(false)` döner.
fn index_file(index: &mut Index, path: &Path) -> io::Result<bool> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let (title, text) = match ext.as_str() {
        "txt" | "md" | "rst" => {
            let raw = read_text(path)?;
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            (title, raw)
        }
        "html" | "htm" => {
            let page = html::extract(&read_text(path)?);
            (page.title, page.text)
        }
        _ => return Ok(false),
    };

    let canonical = fs::canonicalize(path)?;
    let id = clean_path(&canonical);
    let url = file_url(&id);
    Ok(index.add(&id, &title, &url, &text))
}

fn read_text(path: &Path) -> io::Result<String> {
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

/// Windows'un `\\?\` uzun yol önekini kaldırır.
pub(crate) fn clean_path(path: &Path) -> String {
    let s = path.display().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Yerel dosya için tarayıcının açabileceği bir `file://` adresi üretir.
pub(crate) fn file_url(id: &str) -> String {
    if id.starts_with('/') {
        format!("file://{id}")
    } else {
        format!("file:///{}", id.replace('\\', "/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("msrs-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn indexes_supported_files_and_skips_others() {
        let dir = temp_dir("ingest");
        fs::create_dir_all(dir.join("alt")).unwrap();
        fs::write(dir.join("a.txt"), "ters indeks").unwrap();
        fs::write(dir.join("alt").join("b.md"), "bm25 sıralama").unwrap();
        fs::write(dir.join("resim.png"), [0u8, 1, 2]).unwrap();

        let mut index = Index::new();
        let report = index_path(&mut index, &dir).unwrap();
        fs::remove_dir_all(&dir).ok();

        assert_eq!(
            report,
            Report {
                added: 2,
                skipped: 0
            }
        );
        assert_eq!(index.len(), 2);
    }

    #[test]
    fn missing_root_is_an_error() {
        let mut index = Index::new();
        let missing = std::env::temp_dir().join("msrs-yok-bu-klasor-hic-olmadi");
        assert!(index_path(&mut index, &missing).is_err());
    }

    #[test]
    fn strips_windows_prefix_and_builds_file_url() {
        assert_eq!(
            clean_path(Path::new(r"\\?\C:\Users\a.txt")),
            r"C:\Users\a.txt"
        );
        assert_eq!(file_url(r"C:\Users\a.txt"), "file:///C:/Users/a.txt");
        assert_eq!(file_url("/home/a.txt"), "file:///home/a.txt");
    }
}
