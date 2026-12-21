//! Mini Search Rust tarayıcısı.
//!
//! Sekmeler, adres çubuğu, geri/ileri/yenile, geçmiş ve indirilenler listesi
//! bu programa aittir. Web sayfalarını Windows'un WebView2 motoru (Edge ile
//! aynı) çizer. Bu nedenle program yalnızca Windows'ta çalışır.
//!
//! Geçmiş ve indirilenler programın yanındaki `gecmis.tsv` ve
//! `indirilenler.tsv` dosyalarında tutulur.
//!
//! Derleme: `cargo build --release --features browser --bin minisearch-browser`

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(windows)]
mod app {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::{json, Value};
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
    use tao::window::{Window, WindowBuilder};
    use wry::dpi::{LogicalPosition, LogicalSize};
    use wry::{PageLoadEvent, Rect, WebView, WebViewBuilder};

    const APP_NAME: &str = "Mini Search Rust";
    const SEARCH_ENGINE: &str = "https://duckduckgo.com/?q=";
    const TOOLBAR_H: f64 = 88.0;
    const HISTORY_FILE: &str = "gecmis.tsv";
    const DOWNLOADS_FILE: &str = "indirilenler.tsv";
    const LIST_LIMIT: usize = 200;

    const TOOLBAR_HTML: &str = r##"<!doctype html>
<html lang="tr"><head><meta charset="utf-8">
<style>
 html,body{margin:0;height:100%;overflow:hidden;font-family:"Segoe UI",system-ui,sans-serif;background:#e8eaed;user-select:none;color:#202124}
 #tabs{display:flex;align-items:flex-end;height:42px;padding:8px 8px 0;box-sizing:border-box;gap:2px;overflow:hidden;min-width:0}
 .tab{display:flex;align-items:center;flex:0 1 220px;min-width:56px;height:34px;padding:0 6px 0 12px;box-sizing:border-box;background:#d3d6db;border-radius:9px 9px 0 0;font-size:13px;cursor:default}
 .tab.active{background:#fff}
 .tab .name{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
 .tab .x{width:20px;height:20px;border:0;border-radius:50%;background:none;font-size:14px;margin-left:6px;cursor:pointer;color:#5f6368;padding:0;line-height:20px}
 .tab .x:hover{background:#e0e2e5}
 #newtab{flex:0 0 30px;width:30px;height:30px;border:0;border-radius:50%;background:none;font-size:20px;cursor:pointer;color:#5f6368;margin-bottom:2px;padding:0}
 #newtab:hover{background:#c9ccd1}
 #bar{display:flex;align-items:center;gap:4px;height:46px;padding:0 10px;box-sizing:border-box;background:#fff;border-bottom:1px solid #dadce0}
 #brand{display:flex;align-items:center;gap:8px;margin-right:6px;white-space:nowrap;font-size:16px;font-weight:700}
 #brand b{color:#2563eb}
 .nav{width:32px;height:32px;border:0;border-radius:50%;background:none;cursor:pointer;font-size:16px;color:#5f6368;padding:0}
 .nav:hover{background:#f1f3f4}
 #url{flex:1;height:34px;border:1px solid transparent;border-radius:17px;padding:0 16px;font-size:14px;outline:none;background:#f1f3f4;box-sizing:border-box;margin:0 6px}
 #url:focus{background:#fff;border-color:#2563eb;box-shadow:0 1px 4px rgba(0,0,0,.15)}
 .pill{height:30px;padding:0 12px;border:0;border-radius:15px;background:#f1f3f4;color:#202124;font-size:13px;cursor:pointer;white-space:nowrap}
 .pill:hover{background:#e3e6ea}
</style></head><body>
<div id="tabs"></div>
<div id="bar">
 <div id="brand"><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="28" height="28"><rect width="64" height="64" rx="14" fill="#2563eb"/><circle cx="27" cy="27" r="14" fill="none" stroke="#fff" stroke-width="6"/><line x1="38" y1="38" x2="56" y2="56" stroke="#fff" stroke-width="8" stroke-linecap="round"/></svg><span>Mini <b>Search</b> Rust</span></div>
 <button class="nav" id="back" title="Geri">&#8592;</button>
 <button class="nav" id="fwd" title="İleri">&#8594;</button>
 <button class="nav" id="reload" title="Yenile">&#8635;</button>
 <button class="nav" id="home" title="Ana sayfa">&#8962;</button>
 <input id="url" type="text" placeholder="Adres veya arama yazın" spellcheck="false" autocomplete="off">
 <button class="pill" id="hist" title="Geçmiş">Geçmiş</button>
 <button class="pill" id="dl" title="İndirilenler">İndirilenler</button>
</div>
<script>
 const send = (o) => window.ipc.postMessage(JSON.stringify(o));
 const input = document.getElementById('url');
 document.getElementById('back').onclick = () => send({cmd:'back'});
 document.getElementById('fwd').onclick = () => send({cmd:'forward'});
 document.getElementById('reload').onclick = () => send({cmd:'reload'});
 document.getElementById('home').onclick = () => send({cmd:'home'});
 document.getElementById('hist').onclick = () => send({cmd:'history'});
 document.getElementById('dl').onclick = () => send({cmd:'downloads'});
 input.addEventListener('keydown', (e) => {
   if (e.key === 'Enter') { send({cmd:'navigate', input: input.value}); input.blur(); }
   if (e.key === 'Escape') { input.blur(); }
 });
 input.addEventListener('focus', () => input.select());

 function render(s) {
   const tabs = document.getElementById('tabs');
   tabs.innerHTML = '';
   for (const t of s.tabs) {
     const el = document.createElement('div');
     el.className = 'tab' + (t.id === s.active ? ' active' : '');
     el.title = t.title || '';
     el.onclick = () => send({cmd:'switch', id: t.id});
     const name = document.createElement('span');
     name.className = 'name';
     name.textContent = t.title || 'Yeni sekme';
     const x = document.createElement('button');
     x.className = 'x';
     x.textContent = '×';
     x.title = 'Sekmeyi kapat';
     x.onclick = (e) => { e.stopPropagation(); send({cmd:'close', id: t.id}); };
     el.appendChild(name);
     el.appendChild(x);
     tabs.appendChild(el);
   }
   const plus = document.createElement('button');
   plus.id = 'newtab';
   plus.textContent = '+';
   plus.title = 'Yeni sekme';
   plus.onclick = () => send({cmd:'newtab'});
   tabs.appendChild(plus);
   if (document.activeElement !== input) input.value = s.url || '';
 }
</script>
</body></html>"##;

    const START_HTML: &str = r##"<!doctype html>
<html lang="tr"><head><meta charset="utf-8"><title>Mini Search Rust</title>
<style>
 body{margin:0;min-height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;font-family:"Segoe UI",system-ui,sans-serif;background:#f8fafc;color:#111}
 .logo{width:96px;height:96px}
 h1{font-size:60px;margin:16px 0 28px;letter-spacing:-1.5px;font-weight:800}
 h1 b{color:#2563eb}
 form{width:min(680px,90vw);display:flex}
 input{flex:1;min-width:0;font-size:18px;padding:15px 22px;border:1px solid #cbd5e1;border-right:0;border-radius:30px 0 0 30px;outline:none;background:#fff}
 input:focus{border-color:#2563eb}
 button{font-size:18px;padding:0 28px;border:0;border-radius:0 30px 30px 0;background:#2563eb;color:#fff;cursor:pointer}
 button:hover{background:#1d4ed8}
</style></head><body>
<!--LOGO-->
<h1>Mini <b>Search</b> Rust</h1>
<form action="https://duckduckgo.com/" method="get">
 <input name="q" autofocus placeholder="Arama yapın veya adres yazın" autocomplete="off">
 <button>Ara</button>
</form>
</body></html>"##;

    const LOGO_96: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="96" height="96" class="logo"><rect width="64" height="64" rx="14" fill="#2563eb"/><circle cx="27" cy="27" r="14" fill="none" stroke="#fff" stroke-width="6"/><line x1="38" y1="38" x2="56" y2="56" stroke="#fff" stroke-width="8" stroke-linecap="round"/></svg>"##;

    const LIST_CSS: &str = "body{margin:0;font-family:\"Segoe UI\",system-ui,sans-serif;background:#f8f9fa;color:#202124}\
header{background:#fff;padding:22px 32px;border-bottom:1px solid #e0e0e0}\
h1{margin:0;font-size:22px;font-weight:700}\
main{padding:18px 32px}\
ul{list-style:none;padding:0;margin:0;background:#fff;border:1px solid #e0e0e0;border-radius:10px;overflow:hidden}\
li{padding:12px 16px;border-bottom:1px solid #f0f0f0;display:flex;flex-direction:column;gap:3px}\
li:last-child{border-bottom:0}\
li a{color:#1a0dab;text-decoration:none;font-size:15px;word-break:break-all}\
li a:hover{text-decoration:underline}\
li b{font-size:15px;font-weight:600}\
li span{color:#5f6368;font-size:12px;word-break:break-all}\
.empty{color:#5f6368}";

    /// Uygulama içi olaylar.
    #[derive(Debug)]
    enum UserEvent {
        /// Adres çubuğu ya da toolbar'dan gelen JSON komutu.
        Ipc(String),
        /// Sayfa yüklemesi başladı ya da bitti.
        PageLoad {
            id: u32,
            url: String,
            finished: bool,
        },
        /// Sayfanın başlığı değişti.
        Title { id: u32, title: String },
        /// Sayfa yeni pencere açmak istedi; yeni sekme olarak açılır.
        OpenTab(String),
        /// Bir indirme bitti.
        DownloadDone { url: String, path: String, ok: bool },
    }

    struct Tab {
        id: u32,
        view: WebView,
        url: String,
        title: String,
    }

    struct Browser {
        window: Window,
        toolbar: WebView,
        tabs: Vec<Tab>,
        active: u32,
        next_id: u32,
        proxy: EventLoopProxy<UserEvent>,
        dir: PathBuf,
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let event_loop: EventLoop<UserEvent> =
            EventLoopBuilder::<UserEvent>::with_user_event().build();
        let proxy = event_loop.create_proxy();
        let window = WindowBuilder::new()
            .with_title(APP_NAME)
            .with_maximized(true)
            .with_window_icon(window_icon())
            .with_inner_size(LogicalSize::new(1200.0, 800.0))
            .build(&event_loop)?;

        let mut browser = Browser::new(window, proxy, data_dir())?;

        event_loop.run(move |event, _target, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => *control_flow = ControlFlow::Exit,
                Event::WindowEvent {
                    event: WindowEvent::Resized(_),
                    ..
                } => browser.layout(),
                Event::UserEvent(ev) => browser.handle(ev),
                _ => {}
            }
        })
    }

    impl Browser {
        fn new(
            window: Window,
            proxy: EventLoopProxy<UserEvent>,
            dir: PathBuf,
        ) -> Result<Self, wry::Error> {
            let ipc_proxy = proxy.clone();
            let toolbar = WebViewBuilder::new()
                .with_html(TOOLBAR_HTML)
                .with_bounds(toolbar_rect(&window))
                .with_ipc_handler(move |req| {
                    let _ = ipc_proxy.send_event(UserEvent::Ipc(req.into_body()));
                })
                .build_as_child(&window)?;

            let mut browser = Browser {
                window,
                toolbar,
                tabs: Vec::new(),
                active: 0,
                next_id: 1,
                proxy,
                dir,
            };
            browser.open_tab(&start_url())?;
            Ok(browser)
        }

        fn open_tab(&mut self, url: &str) -> Result<(), wry::Error> {
            let id = self.next_id;
            self.next_id += 1;

            let nav_proxy = self.proxy.clone();
            let title_proxy = self.proxy.clone();
            let popup_proxy = self.proxy.clone();
            let download_proxy = self.proxy.clone();
            let view = WebViewBuilder::new()
                .with_url(url)
                .with_bounds(content_rect(&self.window))
                .with_on_page_load_handler(move |event: PageLoadEvent, loaded: String| {
                    let finished = matches!(event, PageLoadEvent::Finished);
                    let _ = nav_proxy.send_event(UserEvent::PageLoad {
                        id,
                        url: loaded,
                        finished,
                    });
                })
                .with_document_title_changed_handler(move |title: String| {
                    let _ = title_proxy.send_event(UserEvent::Title { id, title });
                })
                .with_new_window_req_handler(move |new_url: String| {
                    let _ = popup_proxy.send_event(UserEvent::OpenTab(new_url));
                    // false: pencere açılmasın, yeni sekme olarak açılsın.
                    false
                })
                .with_download_started_handler(|_url: String, _path: &mut PathBuf| true)
                .with_download_completed_handler(
                    move |done_url: String, path: Option<PathBuf>, ok: bool| {
                        let path = path.map(|p| p.display().to_string()).unwrap_or_default();
                        let _ = download_proxy.send_event(UserEvent::DownloadDone {
                            url: done_url,
                            path,
                            ok,
                        });
                    },
                )
                .build_as_child(&self.window)?;

            self.tabs.push(Tab {
                id,
                view,
                url: url.to_string(),
                title: "Yeni sekme".to_string(),
            });
            self.active = id;
            self.show_active();
            self.push_state();
            Ok(())
        }

        fn close_tab(&mut self, id: u32) {
            let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
                return;
            };
            self.tabs.remove(pos);
            if self.tabs.is_empty() {
                let _ = self.open_tab(&start_url());
                return;
            }
            if self.active == id {
                self.active = self.tabs[pos.min(self.tabs.len() - 1)].id;
            }
            self.show_active();
            self.push_state();
        }

        fn switch_to(&mut self, id: u32) {
            if self.tabs.iter().any(|t| t.id == id) {
                self.active = id;
                self.show_active();
                self.push_state();
            }
        }

        /// Yalnızca etkin sekmeyi görünür yapar ve ona odaklanır.
        fn show_active(&self) {
            for tab in &self.tabs {
                let _ = tab.view.set_visible(tab.id == self.active);
            }
            if let Some(tab) = self.active_tab() {
                let _ = tab.view.focus();
            }
        }

        fn active_tab(&self) -> Option<&Tab> {
            self.tabs.iter().find(|t| t.id == self.active)
        }

        fn active_tab_mut(&mut self) -> Option<&mut Tab> {
            let active = self.active;
            self.tabs.iter_mut().find(|t| t.id == active)
        }

        fn navigate(&mut self, input: &str) {
            let url = normalize(input);
            if let Some(tab) = self.active_tab_mut() {
                let _ = tab.view.load_url(&url);
                tab.url = url;
            }
            self.push_state();
        }

        fn script(&self, js: &str) {
            if let Some(tab) = self.active_tab() {
                let _ = tab.view.evaluate_script(js);
            }
        }

        fn layout(&self) {
            let _ = self.toolbar.set_bounds(toolbar_rect(&self.window));
            for tab in &self.tabs {
                let _ = tab.view.set_bounds(content_rect(&self.window));
            }
        }

        fn handle(&mut self, event: UserEvent) {
            match event {
                UserEvent::Ipc(body) => self.handle_command(&body),
                UserEvent::PageLoad { id, url, finished } => {
                    let mut record = None;
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.url = url.clone();
                        if finished && !url.starts_with("data:") {
                            record = Some(tab.title.clone());
                        }
                    }
                    if let Some(title) = record {
                        append_line(
                            &self.dir.join(HISTORY_FILE),
                            &[&now().to_string(), &url, &title],
                        );
                    }
                    self.push_state();
                }
                UserEvent::Title { id, title } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.title = title;
                    }
                    self.push_state();
                }
                UserEvent::OpenTab(url) => {
                    let _ = self.open_tab(&url);
                }
                UserEvent::DownloadDone { url, path, ok } => {
                    let status = if ok { "tamamlandı" } else { "başarısız" };
                    append_line(
                        &self.dir.join(DOWNLOADS_FILE),
                        &[&now().to_string(), status, &path, &url],
                    );
                }
            }
        }

        fn handle_command(&mut self, body: &str) {
            let Ok(msg) = serde_json::from_str::<Value>(body) else {
                return;
            };
            let id = msg["id"].as_u64().map(|v| v as u32);
            match msg["cmd"].as_str().unwrap_or("") {
                "navigate" => {
                    let input = msg["input"].as_str().unwrap_or("").to_string();
                    self.navigate(&input);
                }
                "back" => self.script("history.back()"),
                "forward" => self.script("history.forward()"),
                "reload" => self.script("location.reload()"),
                "home" => self.navigate(&start_url()),
                "newtab" => {
                    let _ = self.open_tab(&start_url());
                }
                "history" => {
                    let url = self.history_page();
                    let _ = self.open_tab(&url);
                }
                "downloads" => {
                    let url = self.downloads_page();
                    let _ = self.open_tab(&url);
                }
                "switch" => {
                    if let Some(id) = id {
                        self.switch_to(id);
                    }
                }
                "close" => {
                    if let Some(id) = id {
                        self.close_tab(id);
                    }
                }
                _ => {}
            }
        }

        /// Geçmiş listesini data: adresi olarak üretir (en yeni en üstte).
        fn history_page(&self) -> String {
            let rows = read_rows(&self.dir.join(HISTORY_FILE));
            let mut items = String::new();
            for row in rows.iter().rev().take(LIST_LIMIT) {
                let url = field(row, 2);
                let title = field(row, 3);
                let shown = if title.is_empty() { url } else { title };
                items.push_str(&format!(
                    "<li><a href=\"{}\">{}</a><span>{}</span></li>",
                    html_escape(url),
                    html_escape(shown),
                    html_escape(url)
                ));
            }
            list_page("Geçmiş", &items, "Henüz geçmiş yok.")
        }

        /// İndirilenler listesini data: adresi olarak üretir (en yeni en üstte).
        fn downloads_page(&self) -> String {
            let rows = read_rows(&self.dir.join(DOWNLOADS_FILE));
            let mut items = String::new();
            for row in rows.iter().rev().take(LIST_LIMIT) {
                let status = field(row, 2);
                let path = field(row, 3);
                let url = field(row, 4);
                let name = Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path);
                items.push_str(&format!(
                    "<li><b>{}</b><span>{} · {}</span><span>{}</span></li>",
                    html_escape(name),
                    html_escape(status),
                    html_escape(path),
                    html_escape(url)
                ));
            }
            list_page("İndirilenler", &items, "Henüz indirme yok.")
        }

        /// Adres çubuğunu ve sekme listesini güncel duruma getirir.
        fn push_state(&self) {
            let url = self
                .active_tab()
                .map(|t| t.url.clone())
                .filter(|u| !u.starts_with("data:"))
                .unwrap_or_default();
            let tabs: Vec<Value> = self
                .tabs
                .iter()
                .map(|t| json!({ "id": t.id, "title": t.title }))
                .collect();
            let state = json!({ "active": self.active, "url": url, "tabs": tabs });
            let _ = self.toolbar.evaluate_script(&format!("render({state})"));
        }
    }

    /// Programın bulunduğu klasör: geçmiş ve indirme dosyaları burada tutulur.
    fn data_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    /// Tab ile ayrılmış bir satır ekler. Alanlardaki tab ve satır sonları boşluğa çevrilir.
    fn append_line(file: &Path, fields: &[&str]) {
        let line = fields
            .iter()
            .map(|f| {
                f.chars()
                    .map(|c| {
                        if matches!(c, '\t' | '\n' | '\r') {
                            ' '
                        } else {
                            c
                        }
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\t");
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
            let _ = writeln!(f, "{line}");
        }
    }

    /// Tab ile ayrılmış dosyayı satırlara ayırır. Dosya yoksa boş döner.
    fn read_rows(file: &Path) -> Vec<Vec<String>> {
        std::fs::read_to_string(file)
            .unwrap_or_default()
            .lines()
            .map(|l| l.split('\t').map(str::to_string).collect())
            .collect()
    }

    /// Satırdaki alanı döndürür. Sütun yoksa boş metin döner.
    fn field(row: &[String], column: usize) -> &str {
        row.get(column.saturating_sub(1))
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Liste sayfasını (geçmiş, indirilenler) data: adresi olarak üretir.
    fn list_page(title: &str, items: &str, empty_text: &str) -> String {
        let body = if items.is_empty() {
            format!("<p class=\"empty\">{empty_text}</p>")
        } else {
            format!("<ul>{items}</ul>")
        };
        let html = format!(
            "<!doctype html><html lang=\"tr\"><head><meta charset=\"utf-8\"><title>{title}</title><style>{LIST_CSS}</style></head><body><header><h1>{title}</h1></header><main>{body}</main></body></html>"
        );
        format!("data:text/html;charset=utf-8,{}", encode(&html))
    }

    /// Başlangıç sayfası, bir `data:` adresi olarak açılır.
    fn start_url() -> String {
        let html = START_HTML.replace("<!--LOGO-->", LOGO_96);
        format!("data:text/html;charset=utf-8,{}", encode(&html))
    }

    /// Pencere simgesi: mavi zemin üzerinde beyaz büyüteç.
    fn window_icon() -> Option<tao::window::Icon> {
        const N: u32 = 64;
        let mut px = vec![0u8; (N * N * 4) as usize];
        for y in 0..N {
            for x in 0..N {
                let (fx, fy) = (x as f32, y as f32);
                let ring = (((fx - 27.0).powi(2) + (fy - 27.0).powi(2)).sqrt() - 14.0).abs() <= 3.0;
                let handle = (fx - fy).abs() < 5.0 && (36.0..=58.0).contains(&fx);
                let (r, g, b) = if ring || handle {
                    (255, 255, 255)
                } else {
                    (37, 99, 235)
                };
                let i = ((y * N + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        tao::window::Icon::from_rgba(px, N, N).ok()
    }

    fn logical_size(window: &Window) -> (f64, f64) {
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        (size.width, size.height)
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            position: LogicalPosition::new(x, y).into(),
            size: LogicalSize::new(w, h).into(),
        }
    }

    fn toolbar_rect(window: &Window) -> Rect {
        let (w, _) = logical_size(window);
        rect(0.0, 0.0, w, TOOLBAR_H)
    }

    fn content_rect(window: &Window) -> Rect {
        let (w, h) = logical_size(window);
        rect(0.0, TOOLBAR_H, w, (h - TOOLBAR_H).max(1.0))
    }

    /// Adres çubuğu girdisini gidilecek adrese çevirir.
    /// Boşluksuz ve noktalı girdi site adresi sayılır; diğerleri arama olur.
    fn normalize(input: &str) -> String {
        let t = input.trim();
        if t.is_empty() {
            return start_url();
        }
        let lower = t.to_ascii_lowercase();
        if ["http://", "https://", "file://", "about:", "data:"]
            .iter()
            .any(|p| lower.starts_with(p))
        {
            return t.to_string();
        }
        if !t.contains(char::is_whitespace) && t.contains('.') {
            return format!("https://{t}");
        }
        format!("{SEARCH_ENGINE}{}", encode(t))
    }

    fn encode(s: &str) -> String {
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

    fn html_escape(s: &str) -> String {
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
}

#[cfg(windows)]
fn main() {
    if let Err(e) = app::run() {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "Mini Search Rust tarayıcısı şimdilik yalnızca Windows'ta çalışır (WebView2 gerekir)."
    );
    std::process::exit(1);
}
