//! minisearch-gui: masaüstü penceresi (egui).
//!
//! Derleme: `cargo build --release --features gui --bin minisearch-gui`
//!
//! Pencere, arama kutusu, klasör ekleme alanı ve sonuç listesi içerir.
//! Sonuna tıklayınca dosya, Windows'ta varsayılan programda açılır.
//! İndeks dosyası (`indeks.bin`) programın yanına kaydedilir.

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui;
use minisearch::{ingest, Hit, Index};

const INDEX_FILE: &str = "indeks.bin";
const RESULT_LIMIT: usize = 50;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 680.0])
            .with_title("minisearch"),
        ..Default::default()
    };
    eframe::run_native(
        "minisearch",
        options,
        Box::new(|_cc| Box::new(App::load())),
    )
}

struct App {
    index: Index,
    index_path: PathBuf,
    query: String,
    folder: String,
    hits: Vec<Hit>,
    status: String,
}

impl App {
    fn load() -> Self {
        let index_path = program_dir().join(INDEX_FILE);
        let (index, status) = if index_path.exists() {
            match Index::load(&index_path) {
                Ok(index) => {
                    let msg = format!("{} belge yüklendi.", index.len());
                    (index, msg)
                }
                Err(e) => (Index::new(), format!("İndeks okunamadı: {e}")),
            }
        } else {
            (
                Index::new(),
                "Başlamak için bir klasör ekleyin.".to_string(),
            )
        };
        Self {
            index,
            index_path,
            query: String::new(),
            folder: String::new(),
            hits: Vec::new(),
            status,
        }
    }

    fn run_search(&mut self) {
        self.hits = self.index.search(&self.query, RESULT_LIMIT);
        self.status = if self.query.trim().is_empty() {
            String::new()
        } else {
            format!("{} sonuç", self.hits.len())
        };
    }

    fn add_folder(&mut self) {
        let path = self.folder.trim().trim_matches('"').to_string();
        if path.is_empty() {
            self.status = "Klasör yolu boş.".to_string();
            return;
        }
        self.status = match ingest::index_path(&mut self.index, Path::new(&path)) {
            Ok(report) => match self.index.save(&self.index_path) {
                Ok(()) => format!(
                    "{} belge eklendi, {} dosya atlandı.",
                    report.added, report.skipped
                ),
                Err(e) => format!("İndeks kaydedilemedi: {e}"),
            },
            Err(e) => format!("Klasör okunamadı: {e}"),
        };
        self.run_search();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("minisearch");
                ui.label(format!("{} belge", self.index.len()));
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let width = (ui.available_width() - 90.0).max(120.0);
                let edit = egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Ara...")
                    .desired_width(width);
                let response = ui.add(edit);
                let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Ara").clicked() || enter {
                    self.run_search();
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Klasör:");
                let width = (ui.available_width() - 110.0).max(120.0);
                let edit = egui::TextEdit::singleline(&mut self.folder)
                    .hint_text(r"C:\Users\ad\Documents")
                    .desired_width(width);
                ui.add(edit);
                if ui.button("Klasörü ekle").clicked() {
                    self.add_folder();
                }
            });
            ui.add_space(6.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.label(self.status.as_str());
            ui.add_space(3.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.hits.is_empty() {
                let text = if self.query.trim().is_empty() {
                    "Sonuçlar burada görünecek."
                } else {
                    "Sonuç bulunamadı."
                };
                ui.label(text);
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for hit in &self.hits {
                    ui.add_space(8.0);
                    let title = if hit.title.is_empty() {
                        hit.url.as_str()
                    } else {
                        hit.title.as_str()
                    };
                    if ui.link(egui::RichText::new(title).size(17.0)).clicked() {
                        open_path(&hit.url);
                    }
                    ui.label(
                        egui::RichText::new(&hit.url)
                            .small()
                            .color(egui::Color32::from_rgb(0, 110, 0)),
                    );
                    ui.label(hit.snippet.as_str());
                }
            });
        });
    }
}

/// Programın bulunduğu klasör. Yoksa geçerli klasör.
fn program_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `file://` adresini yerel yola çevirip varsayılan programda açar.
fn open_path(url: &str) {
    let rest = url.strip_prefix("file:///").unwrap_or(url);
    let target = if cfg!(windows) {
        rest.replace('/', "\\")
    } else {
        format!("/{rest}")
    };

    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd")
        .args(["/C", "start", "", &target])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(&target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(&target).spawn();
}
