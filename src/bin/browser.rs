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
    use wry::{PageLoadEvent, ProxyConfig, ProxyEndpoint, Rect, WebView, WebViewBuilder};

    const APP_NAME: &str = "Mini Search Rust";
    const TOOLBAR_H: f64 = 88.0;
    const HISTORY_FILE: &str = "gecmis.tsv";
    const DOWNLOADS_FILE: &str = "indirilenler.tsv";
    const LIST_LIMIT: usize = 200;
    const SETTINGS_FILE: &str = "ayarlar.json";
    const SETTING_KEYS: &[&str] = &[
        "tema",
        "efektler",
        "ram_tasarrufu",
        "arama_motoru",
        "proxy_tur",
        "proxy_host",
        "proxy_port",
    ];
    const TEMALAR: &[&str] = &["sade", "neon", "parlak", "sistem"];
    const ARAMA_MOTORLARI: &[&str] = &["duckduckgo", "google", "bing"];
    const PROXY_TURLERI: &[&str] = &["yok", "http", "socks5"];

    const TOOLBAR_HTML: &str = r##"<!doctype html>
<html lang="tr"><head><meta charset="utf-8">
<style>
 html,body{margin:0;height:100%;overflow:hidden;font-family:"Segoe UI",system-ui,sans-serif;background:#fff;user-select:none;color:#202124}
 #strip{display:flex;align-items:flex-end;height:40px;box-sizing:border-box;background:#bfe6f5;padding-left:6px;overflow:hidden}
 #logo{width:20px;height:20px;flex:0 0 20px;margin:0 8px 10px 4px;cursor:default}
 #tabs{display:flex;align-items:flex-end;flex:0 1 auto;min-width:0;height:40px;padding-top:6px;box-sizing:border-box;overflow:hidden}
 .tab{position:relative;display:flex;align-items:center;flex:0 1 220px;min-width:56px;height:34px;padding:0 4px 0 12px;box-sizing:border-box;background:transparent;border-radius:8px 8px 0 0;font-size:13px;cursor:default;margin-right:1px}
 .tab:hover{background:rgba(255,255,255,.45)}
 .tab.active,.tab.active:hover{background:#fff}
 .tab:not(.active):not(:hover)::after{content:"";position:absolute;right:0;top:9px;height:16px;width:1px;background:#8cc4d8}
 .tab .name{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding-right:4px}
 .tab .x{width:22px;height:22px;flex:0 0 22px;border:0;border-radius:50%;background:none;font-size:16px;cursor:pointer;color:#5f6368;padding:0;line-height:20px}
 .tab .x:hover{background:#dadce0}
 #newtab{flex:0 0 30px;width:30px;height:30px;margin:0 0 3px 6px;border:0;border-radius:50%;background:none;font-size:20px;cursor:pointer;color:#3c4043;padding:0;line-height:28px}
 #newtab:hover{background:rgba(255,255,255,.55)}
 #drag{flex:1 1 0;min-width:16px;height:40px}
 #caps{display:flex;flex:0 0 auto;height:40px}
 .cap{width:46px;height:40px;border:0;background:none;padding:0;display:flex;align-items:center;justify-content:center;color:#202124;cursor:default}
 .cap:hover{background:rgba(0,0,0,.08)}
 .cap.close:hover{background:#c42b1c;color:#fff}
 .cap svg{width:10px;height:10px;fill:none;stroke:currentColor;stroke-width:1.2}
 #bar{display:flex;align-items:center;gap:2px;height:48px;padding:0 8px;box-sizing:border-box;background:#fff;border-bottom:1px solid #dadce0}
 .nav,.ico{width:32px;height:32px;flex:0 0 32px;border:0;border-radius:50%;background:none;cursor:pointer;color:#5f6368;padding:0;display:flex;align-items:center;justify-content:center}
 .nav:hover,.ico:hover{background:#f1f3f4}
 .nav svg,.ico svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
 #omni{flex:1;display:flex;align-items:center;gap:8px;height:36px;margin:0 6px;padding:0 14px;box-sizing:border-box;background:#dee1e6;border:1px solid transparent;border-radius:18px}
 #omni:hover{background:#d5d9de}
 #omni:focus-within{background:#fff;border-color:#2563eb;box-shadow:0 1px 3px rgba(60,64,67,.3)}
 #omni .omi{width:16px;height:16px;flex:0 0 16px;fill:none;stroke:#5f6368;stroke-width:2;stroke-linecap:round}
 #url{flex:1;min-width:0;height:100%;border:0;background:transparent;font-size:14px;outline:none;color:#202124;padding:0}
 html[data-efekt="false"] *{transition:none!important;animation:none!important}
 html[data-tema=neon] body{background:#070b16}
 html[data-tema=neon] #strip{background:#0a1020}
 html[data-tema=neon] #bar{background:#0d1426;border-bottom-color:#1e2a4a}
 html[data-tema=neon] .tab{color:#cbd5e1}
 html[data-tema=neon] .tab.active{background:#0d1426;box-shadow:inset 0 2px 0 #22d3ee}
 html[data-tema=neon] .tab:hover{background:rgba(34,211,238,.08)}
 html[data-tema=neon] #newtab,html[data-tema=neon] .tab .x,html[data-tema=neon] .cap,html[data-tema=neon] .nav,html[data-tema=neon] .ico{color:#e2e8f0}
 html[data-tema=neon] .nav:hover,html[data-tema=neon] .ico:hover{background:#16213a}
 html[data-tema=neon] #omni{background:#16213a}
 html[data-tema=neon] #omni .omi{stroke:#22d3ee}
 html[data-tema=neon] #url{color:#e2e8f0}
 html[data-tema=neon] #omni:focus-within{background:#0d1426;border-color:#22d3ee;box-shadow:0 0 12px rgba(34,211,238,.45)}
 html[data-tema=neon] #logo{filter:drop-shadow(0 0 6px #22d3ee)}
 html[data-tema=parlak] #strip{background:#ffd23f}
 html[data-tema=parlak] .tab.active{background:#fff}
 html[data-tema=parlak] #bar{border-bottom:2px solid #ffd23f}
 html[data-tema=parlak] #omni:focus-within{border-color:#ff2d75;box-shadow:0 0 0 2px rgba(255,45,117,.25)}
 html[data-tema=parlak] .nav,html[data-tema=parlak] .ico{color:#202124}
</style></head><body>
<div id="strip">
 <img id="logo" alt="" src="data:image/png;base64,<!--LOGO_B64-->">
 <div id="tabs"></div>
 <div id="drag"></div>
 <div id="caps">
  <button class="cap" id="min" title="Küçült"><svg viewBox="0 0 10 10"><path d="M0 5h10"/></svg></button>
  <button class="cap" id="max" title="Büyüt"><svg viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9"/></svg></button>
  <button class="cap close" id="close" title="Kapat"><svg viewBox="0 0 10 10"><path d="M0 0L10 10M10 0L0 10"/></svg></button>
 </div>
</div>
<div id="bar">
 <button class="nav" id="back" title="Geri"><svg viewBox="0 0 24 24"><path d="M19 12H5M12 19l-7-7 7-7"/></svg></button>
 <button class="nav" id="fwd" title="İleri"><svg viewBox="0 0 24 24"><path d="M5 12h14M12 5l7 7-7 7"/></svg></button>
 <button class="nav" id="reload" title="Yenile"><svg viewBox="0 0 24 24"><path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><path d="M21 3v5h-5"/></svg></button>
 <button class="nav" id="home" title="Ana sayfa"><svg viewBox="0 0 24 24"><path d="M3 11l9-8 9 8"/><path d="M5 10v10h14V10"/></svg></button>
 <div id="omni"><svg class="omi" viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg><input id="url" type="text" placeholder="Adres veya arama yazın" spellcheck="false" autocomplete="off"></div>
 <button class="ico" id="settings" title="Ayarlar"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="9" stroke-dasharray="4 3"/></svg></button>
 <button class="ico" id="hist" title="Geçmiş"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg></button>
 <button class="ico" id="dl" title="İndirilenler"><svg viewBox="0 0 24 24"><path d="M12 3v12M7 10l5 5 5-5M4 21h16"/></svg></button>
</div>
<script>
 const send = (o) => window.ipc.postMessage(JSON.stringify(o));
 const input = document.getElementById('url');
 document.getElementById('back').onclick = () => send({cmd:'back'});
 document.getElementById('fwd').onclick = () => send({cmd:'forward'});
 document.getElementById('reload').onclick = () => send({cmd:'reload'});
 document.getElementById('home').onclick = () => send({cmd:'home'});
 document.getElementById('hist').onclick = () => send({cmd:'history'});
 document.getElementById('settings').onclick = () => send({cmd:'open_settings'});
 document.getElementById('dl').onclick = () => send({cmd:'downloads'});
 document.getElementById('min').onclick = () => send({cmd:'min'});
 document.getElementById('max').onclick = () => send({cmd:'max'});
 document.getElementById('close').onclick = () => send({cmd:'quit'});
 const dragArea = document.getElementById('drag');
 dragArea.addEventListener('mousedown', (e) => { if (e.button === 0) send({cmd:'drag'}); });
 dragArea.addEventListener('dblclick', () => send({cmd:'max'}));
 input.addEventListener('keydown', (e) => {
   if (e.key === 'Enter') { send({cmd:'navigate', input: input.value}); input.blur(); }
   if (e.key === 'Escape') { input.blur(); }
 });
 input.addEventListener('focus', () => input.select());

 function applyTema(t, efekt) {
   let tema = t;
   if (t === 'sistem') tema = matchMedia('(prefers-color-scheme: dark)').matches ? 'neon' : 'sade';
   document.documentElement.dataset.tema = tema;
   document.documentElement.dataset.efekt = String(efekt);
 }
 __INIT__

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

    const SETTINGS_HTML: &str = r##"<!doctype html>
<html lang="tr"><head><meta charset="utf-8">
<style>
 html,body{margin:0;height:100%;font-family:"Segoe UI",system-ui,sans-serif;background:#f1f3f4;color:#202124;overflow:hidden;user-select:none}
 .wrap{display:flex;height:100%}
 nav{width:230px;flex:0 0 230px;background:#fff;border-right:1px solid #dadce0;padding:16px 0;overflow:auto}
 nav h2{font-size:20px;font-weight:600;margin:4px 20px 16px}
 nav button{display:block;width:calc(100% - 10px);text-align:left;padding:10px 20px;border:0;background:none;font-size:14px;cursor:pointer;color:#202124;border-radius:0 20px 20px 0;margin:0 10px 2px 0;box-sizing:border-box}
 nav button:hover{background:#f1f3f4}
 nav button.on{background:#e8f0fe;color:#1a73e8;font-weight:600}
 nav #geri{color:#5f6368;margin-bottom:12px}
 main{flex:1;padding:28px 40px;overflow:auto}
 main h1{font-size:22px;font-weight:600;margin:0 0 20px}
 .row{display:flex;align-items:center;justify-content:space-between;gap:20px;background:#fff;border-radius:10px;padding:14px 18px;margin-bottom:10px;box-shadow:0 1px 2px rgba(60,64,67,.15)}
 .row small{display:block;color:#5f6368;font-size:12px;margin-top:4px;line-height:1.4}
 select,input[type=text]{font-size:14px;padding:8px 10px;border:1px solid #c4c7c5;border-radius:8px;min-width:220px;background:#fff;color:#202124}
 select:focus,input:focus{outline:2px solid #1a73e8;outline-offset:-1px}
 .sw{position:relative;width:44px;height:24px;flex:0 0 44px;display:inline-block}
 .sw input{opacity:0;width:0;height:0;position:absolute}
 .sw span{position:absolute;inset:0;background:#9aa0a6;border-radius:24px;cursor:pointer;transition:background .2s}
 .sw span:before{content:"";position:absolute;width:18px;height:18px;left:3px;top:3px;background:#fff;border-radius:50%;transition:transform .2s}
 .sw input:checked + span{background:#1a73e8}
 .sw input:checked + span:before{transform:translateX(20px)}
 .btn{padding:8px 16px;border:1px solid #c4c7c5;border-radius:8px;background:#fff;cursor:pointer;font-size:14px;color:#202124}
 .btn:hover{background:#f1f3f4}
 .btn.danger{color:#b3261e;border-color:#f2b8b5}
 .note{font-size:13px;color:#5f6368;margin:6px 2px 14px;line-height:1.5}
 .hide{display:none}
 .sub{font-size:13px;color:#5f6368}
</style></head><body>
<div class="wrap">
 <nav>
  <h2>Ayarlar</h2>
  <button id="geri">← Tarayıcıya dön</button>
  <button data-sec="genel" class="on">Genel</button>
  <button data-sec="gorunum">Görünüm</button>
  <button data-sec="ag">Ağ ve proxy</button>
  <button data-sec="gizlilik">Gizlilik</button>
  <button data-sec="hakkinda">Hakkında</button>
 </nav>
 <main>
  <section id="genel">
   <h1>Genel</h1>
   <div class="row"><div>Arama motoru<small>Adres çubuğundan yapılan aramalar bu motorda açılır</small></div>
    <select data-key="arama_motoru"><option value="duckduckgo">DuckDuckGo</option><option value="google">Google</option><option value="bing">Bing</option></select></div>
   <div class="row"><div>Kurulum paketi<small id="paketAciklama"></small></div><span id="paket" class="sub"></span></div>
  </section>
  <section id="gorunum" class="hide">
   <h1>Görünüm</h1>
   <div class="row"><div>Tema<small>Sade, neon, parlak ya da sistem ayarını izleyen tema</small></div>
    <select data-key="tema"><option value="sade">Sade</option><option value="neon">Neon</option><option value="parlak">Parlak</option><option value="sistem">Sistem</option></select></div>
   <div class="row"><div>Efektler<small>Düğme ve sekme animasyonları</small></div>
    <label class="sw"><input type="checkbox" data-key="efektler"><span></span></label></div>
  </section>
  <section id="ag" class="hide">
   <h1>Ağ ve proxy</h1>
   <p class="note">Kendi proxy sunucunuz varsa buradan bağlanabilirsiniz. Ayarlar yeni sekmelerde uygulanır. Tam etki için tarayıcıyı yeniden açın.</p>
   <div class="row"><div>Proxy türü</div>
    <select data-key="proxy_tur"><option value="yok">Kapalı</option><option value="http">HTTP</option><option value="socks5">SOCKS5</option></select></div>
   <div class="row"><div>Sunucu adresi</div><input type="text" data-key="proxy_host" placeholder="ornek.com" spellcheck="false"></div>
   <div class="row"><div>Port</div><input type="text" data-key="proxy_port" placeholder="1080" inputmode="numeric" spellcheck="false"></div>
  </section>
  <section id="gizlilik" class="hide">
   <h1>Gizlilik</h1>
   <div class="row"><div>Geçmişi temizle<small>Kayıtlı ziyaret listesini siler</small></div><button class="btn danger" id="gecmisSil">Temizle</button></div>
   <div class="row"><div>İndirme listesini temizle<small>Kayıtları siler, indirilen dosyalara dokunmaz</small></div><button class="btn danger" id="indirmeSil">Temizle</button></div>
  </section>
  <section id="hakkinda" class="hide">
   <h1>Hakkında</h1>
   <div class="row"><div>Mini Search Rust<small>Sürüm <span id="surum"></span> · MIT lisansı</small></div></div>
   <div class="row"><div>Ayarları sıfırla<small>Tüm tercihler varsayılan değerlerine döner</small></div><button class="btn danger" id="sifirla">Sıfırla</button></div>
  </section>
 </main>
</div>
<script>
 const send = (o) => window.ipc.postMessage(JSON.stringify(o));
 const secs = document.querySelectorAll('nav button[data-sec]');
 secs.forEach(b => b.onclick = () => {
   secs.forEach(x => x.classList.toggle('on', x === b));
   document.querySelectorAll('main section').forEach(s => s.classList.toggle('hide', s.id !== b.dataset.sec));
 });
 document.getElementById('geri').onclick = () => send({cmd:'close'});
 document.querySelectorAll('[data-key]').forEach(el => {
   el.addEventListener('change', () => {
     const value = el.type === 'checkbox' ? el.checked : el.value;
     send({cmd:'set', key: el.dataset.key, value});
   });
 });
 document.getElementById('gecmisSil').onclick = () => send({cmd:'clear_history'});
 document.getElementById('indirmeSil').onclick = () => send({cmd:'clear_downloads'});
 document.getElementById('sifirla').onclick = () => send({cmd:'reset'});
 function renderSettings(s) {
   document.querySelectorAll('[data-key]').forEach(el => {
     const k = el.dataset.key;
     if (el.type === 'checkbox') el.checked = !!s[k];
     else if (document.activeElement !== el) el.value = s[k] ?? '';
   });
   const premium = s.paket === 'premium';
   document.getElementById('paket').textContent = premium ? 'Premium' : 'Normal';
   document.getElementById('paketAciklama').textContent = premium ? 'Tüm ayarlar açık gelir' : 'Sade görünüm, RAM tasarrufu açık';
   document.getElementById('surum').textContent = s.surum || '';
 }
 send({cmd:'ready'});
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

    /// Logo (128 piksel PNG, base64). Dosya derleme sırasında programın içine gömülür.
    const LOGO_B64: &str = include_str!("../../assets/logo-128.b64");
    /// Pencere simgesi: 64x64 ham RGBA pikseller.
    const ICON_RGBA: &[u8] = include_bytes!("../../assets/icon-64.rgba");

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
        /// Ayarlar sayfasından gelen JSON komutu.
        SettingsIpc(String),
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
        ayarlar: Value,
        settings_view: Option<WebView>,
        settings_open: bool,
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let event_loop: EventLoop<UserEvent> =
            EventLoopBuilder::<UserEvent>::with_user_event().build();
        let proxy = event_loop.create_proxy();
        let window = WindowBuilder::new()
            .with_title(APP_NAME)
            .with_decorations(false)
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
                Event::UserEvent(UserEvent::Ipc(body)) if is_quit(&body) => {
                    *control_flow = ControlFlow::Exit
                }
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
            let ayarlar = load_settings(&dir);
            let ipc_proxy = proxy.clone();
            let toolbar = WebViewBuilder::new()
                .with_html(toolbar_html(&ayarlar))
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
                ayarlar,
                settings_view: None,
                settings_open: false,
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
            let mut builder = WebViewBuilder::new()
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
                );
            if let Some(cfg) = proxy_config(&self.ayarlar) {
                builder = builder.with_proxy_config(cfg);
            }
            let view = builder.build_as_child(&self.window)?;

            self.tabs.push(Tab {
                id,
                view,
                url: url.to_string(),
                title: "Yeni sekme".to_string(),
            });
            self.active = id;
            self.settings_open = false;
            self.show_active();
            self.push_state();
            Ok(())
        }

        fn close_tab(&mut self, id: u32) {
            let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
                return;
            };
            self.tabs.remove(pos);
            self.settings_open = false;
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
                self.settings_open = false;
                self.active = id;
                self.show_active();
                self.push_state();
            }
        }

        /// Ayarlar açıksa yalnızca ayarlar sayfası, değilse etkin sekme görünür.
        fn show_active(&self) {
            for tab in &self.tabs {
                let _ = tab
                    .view
                    .set_visible(!self.settings_open && tab.id == self.active);
            }
            if let Some(view) = &self.settings_view {
                let _ = view.set_visible(self.settings_open);
            }
            if self.settings_open {
                if let Some(view) = &self.settings_view {
                    let _ = view.focus();
                }
            } else if let Some(tab) = self.active_tab() {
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
            self.settings_open = false;
            self.show_active();
            let url = normalize(input, search_url(&self.ayarlar));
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
            if let Some(view) = &self.settings_view {
                let _ = view.set_bounds(content_rect(&self.window));
            }
        }

        /// Ayarlar sayfasını açar. Sayfa ilk kez açılıyorsa oluşturulur.
        fn open_settings(&mut self) -> Result<(), wry::Error> {
            if self.settings_view.is_none() {
                let ipc_proxy = self.proxy.clone();
                let view = WebViewBuilder::new()
                    .with_html(SETTINGS_HTML)
                    .with_bounds(content_rect(&self.window))
                    .with_ipc_handler(move |req| {
                        let _ = ipc_proxy.send_event(UserEvent::SettingsIpc(req.into_body()));
                    })
                    .build_as_child(&self.window)?;
                self.settings_view = Some(view);
            }
            self.settings_open = true;
            self.show_active();
            self.push_settings();
            Ok(())
        }

        /// Ayarlar sayfasına güncel değerleri gönderir.
        fn push_settings(&self) {
            if let Some(view) = &self.settings_view {
                let mut s = self.ayarlar.clone();
                s["surum"] = json!(env!("CARGO_PKG_VERSION"));
                let _ = view.evaluate_script(&format!("renderSettings({s})"));
            }
        }

        /// Ayarlar sayfasından gelen komutları işler.
        fn handle_settings(&mut self, body: &str) {
            let Ok(msg) = serde_json::from_str::<Value>(body) else {
                return;
            };
            match msg["cmd"].as_str().unwrap_or("") {
                "ready" => self.push_settings(),
                "close" => {
                    self.settings_open = false;
                    self.show_active();
                    self.push_state();
                }
                "set" => {
                    let key = msg["key"].as_str().unwrap_or("");
                    if SETTING_KEYS.contains(&key) && valid_setting(key, &msg["value"]) {
                        self.ayarlar[key] = msg["value"].clone();
                        self.save_and_apply();
                    }
                }
                "reset" => {
                    let paket = self.ayarlar["paket"].clone();
                    self.ayarlar = default_settings();
                    self.ayarlar["paket"] = paket;
                    self.save_and_apply();
                }
                "clear_history" => {
                    let _ = std::fs::remove_file(self.dir.join(HISTORY_FILE));
                }
                "clear_downloads" => {
                    let _ = std::fs::remove_file(self.dir.join(DOWNLOADS_FILE));
                }
                _ => {}
            }
        }

        /// Ayarları diske yazar ve açık sayfalara uygular.
        fn save_and_apply(&self) {
            save_settings(&self.dir, &self.ayarlar);
            let _ = self.toolbar.evaluate_script(&format!(
                "applyTema({}, {});",
                self.ayarlar["tema"], self.ayarlar["efektler"]
            ));
            self.push_settings();
        }

        fn handle(&mut self, event: UserEvent) {
            match event {
                UserEvent::Ipc(body) => self.handle_command(&body),
                UserEvent::SettingsIpc(body) => self.handle_settings(&body),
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
                    if input.trim().eq_ignore_ascii_case("ayarlar") {
                        let _ = self.open_settings();
                    } else {
                        self.navigate(&input);
                    }
                }
                "open_settings" => {
                    let _ = self.open_settings();
                }
                "min" => self.window.set_minimized(true),
                "max" => self.window.set_maximized(!self.window.is_maximized()),
                "drag" => {
                    let _ = self.window.drag_window();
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
    /// Kapat düğmesinden gelen komut mu? Bu komut programı tamamen kapatır.
    fn is_quit(body: &str) -> bool {
        serde_json::from_str::<Value>(body)
            .map(|v| v["cmd"] == "quit")
            .unwrap_or(false)
    }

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
        let logo = format!(
            "<img class=\"logo\" width=\"96\" height=\"96\" alt=\"\" src=\"data:image/png;base64,{LOGO_B64}\">"
        );
        let html = START_HTML.replace("<!--LOGO-->", &logo);
        format!("data:text/html;charset=utf-8,{}", encode(&html))
    }

    /// Araç çubuğu HTML'i: logo gömülür, kayıtlı tema ilk açılışta uygulanır.
    fn toolbar_html(ayarlar: &Value) -> String {
        let init = format!(
            "applyTema({}, {});",
            ayarlar["tema"],
            ayarlar["efektler"].as_bool().unwrap_or(false)
        );
        TOOLBAR_HTML
            .replace("<!--LOGO_B64-->", LOGO_B64)
            .replace("__INIT__", &init)
    }

    /// Varsayılan ayarlar. Kurulum sihirbazının yazdığı dosyayla aynı anahtarları kullanır.
    fn default_settings() -> Value {
        json!({
            "paket": "normal",
            "tema": "sade",
            "efektler": false,
            "ram_tasarrufu": true,
            "arama_motoru": "duckduckgo",
            "proxy_tur": "yok",
            "proxy_host": "",
            "proxy_port": ""
        })
    }

    /// Tek bir ayarın değeri geçerli mi?
    fn valid_setting(key: &str, v: &Value) -> bool {
        match key {
            "efektler" | "ram_tasarrufu" => v.is_boolean(),
            "tema" => v.as_str().is_some_and(|s| TEMALAR.contains(&s)),
            "arama_motoru" => v.as_str().is_some_and(|s| ARAMA_MOTORLARI.contains(&s)),
            "proxy_tur" => v.as_str().is_some_and(|s| PROXY_TURLERI.contains(&s)),
            "proxy_host" => v
                .as_str()
                .is_some_and(|s| s.len() <= 255 && !s.contains(char::is_whitespace)),
            "proxy_port" => v.as_str().is_some_and(|s| {
                s.is_empty() || (s.len() <= 5 && s.chars().all(|c| c.is_ascii_digit()))
            }),
            _ => false,
        }
    }

    /// ayarlar.json okunur. Dosya yoksa ya da bozuksa varsayılanlar kullanılır.
    fn load_settings(dir: &Path) -> Value {
        let mut s = default_settings();
        if let Ok(text) = std::fs::read_to_string(dir.join(SETTINGS_FILE)) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) {
                for (k, v) in map {
                    let paket_ok = k == "paket" && v.is_string();
                    if paket_ok || valid_setting(&k, &v) {
                        s[k.as_str()] = v;
                    }
                }
            }
        }
        s
    }

    fn save_settings(dir: &Path, s: &Value) {
        let text = serde_json::to_string_pretty(s).unwrap_or_default();
        let _ = std::fs::write(dir.join(SETTINGS_FILE), text);
    }

    /// Seçili arama motorunun arama adresi.
    fn search_url(s: &Value) -> &'static str {
        match s["arama_motoru"].as_str() {
            Some("google") => "https://www.google.com/search?q=",
            Some("bing") => "https://www.bing.com/search?q=",
            _ => "https://duckduckgo.com/?q=",
        }
    }

    /// Proxy ayarı doluysa WebView'e verilecek proxy yapılandırması.
    fn proxy_config(s: &Value) -> Option<ProxyConfig> {
        let host = s["proxy_host"].as_str().unwrap_or("").trim();
        let port = s["proxy_port"].as_str().unwrap_or("").trim();
        if host.is_empty() || port.is_empty() {
            return None;
        }
        let endpoint = ProxyEndpoint {
            host: host.to_string(),
            port: port.to_string(),
        };
        match s["proxy_tur"].as_str().unwrap_or("yok") {
            "http" => Some(ProxyConfig::Http(endpoint)),
            "socks5" => Some(ProxyConfig::Socks5(endpoint)),
            _ => None,
        }
    }

    /// Pencere simgesi: logonun 64x64 hali.
    fn window_icon() -> Option<tao::window::Icon> {
        tao::window::Icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).ok()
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
    fn normalize(input: &str, search: &str) -> String {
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
        format!("{search}{}", encode(t))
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
