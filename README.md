# minisearch-rs

Rust ile **sıfırdan** yazılmış, **sıfır dış bağımlılıklı** küçük bir arama motoru. Yalnızca Rust standart kütüphanesi kullanılır.

> **Platform desteği: yalnızca Windows x64.** Linux ve macOS derlemeleri desteklenmez.

İçerdikleri:

- **Tokenizer**: Türkçe'ye duyarlı küçük harf dönüşümü (`İ` → `i`) ve Türkçe/İngilizce durak kelime listesi.
- **Ters indeks** (inverted index): terim → belge ve frekans eşlemesi.
- **BM25** sıralaması (`k1 = 1.5`, `b = 0.75`).
- **Alıntı (snippet)**: sonuçta sorgu terimlerinin geçtiği yerin kısa önizlemesi.
- **İkili indeks dosyası**: kendi biçimimizle kaydet / yükle; bozuk dosyaları reddeder.
- **HTML ayrıştırıcı**: başlık ve görünür metin; `script`, `style` içerikleri atlanır.
- **Tarayıcı** (`minisearch-browser`): sekmeler, adres çubuğu ve geri/ileri/yenile; sayfaları Windows WebView2 (Edge) motoru çizer.
- **Masaüstü penceresi** (`minisearch-gui`, egui ile): arama, klasör ekleme ve sonuç listesi.
- **HTTP arayüzü** (`minisearch serve`): `std::net::TcpListener` ile, `/search?q=...` ve JSON için `/api/search?q=...`.

## Hazır programı indirin (Rust gerekmez)

[Releases](https://github.com/alpokurtul/minisearch-rs/releases) sayfasından Windows x64 için imzalı EXE dosyalarını indirin:

- `minisearch-gui-windows-x64.exe` — masaüstü penceresi
- `minisearch-windows-x64.exe` — komut satırı
- `minisearch-browser-windows-x64.exe` — tarayıcı

Tarayıcı Windows WebView2 gerektirir. Windows 10/11 sistemlerinde genellikle yüklüdür.

## Kurulum ve derleme

Windows 10/11 x64 ve Rust 1.75+ gerekir.

```powershell
git clone https://github.com/alpokurtul/minisearch-rs.git
cd minisearch-rs
cargo build --release
.\target\release\minisearch.exe --help
```

İsteğe bağlı arayüzleri derlemek için:

```powershell
cargo build --release --features gui --bin minisearch-gui
cargo build --release --features browser --bin minisearch-browser
```

## EXE dijital imzası

Yayınlanan tüm EXE dosyaları Windows Authenticode ile SHA-256 kullanılarak imzalanır ve RFC 3161 zaman damgası alır. GitHub Actions sürüm iş akışı imzayı doğrulamadan dosyaları yayınlamaz.

Depo yöneticisi, GitHub Actions secrets bölümüne şu iki değeri eklemelidir:

- `WINDOWS_CERTIFICATE_BASE64`: kod imzalama sertifikasının PFX dosyasının Base64 içeriği.
- `WINDOWS_CERTIFICATE_PASSWORD`: PFX parolası.

Özel anahtarı veya PFX parolasını depoya, kaynak koda ya da loglara eklemeyin. Geçerli bir kod imzalama sertifikası olmadan yayın işi bilerek başarısız olur. İmzalama, yayınlanan dosyanın yayıncı kimliğini ve bütünlüğünü doğrulamaya yardımcı olur; tek başına SmartScreen itibar uyarılarının hemen kalkacağını garanti etmez.

## Boyut

Hafiflik bu projenin temel hedefidir:

- Release binary: yaklaşık **430 KB** (CLI için; GUI ve tarayıcı daha büyüktür).
- Çekirdek arama motoru: yalnızca Rust standart kütüphanesi.
- Çalışma zamanı belleği: indeks boyutuna bağlıdır.

## Kullanım

Klasördeki belgeleri indeksle (`.txt`, `.md`, `.rst`, `.html`, `.htm`; özyinelemeli):

```powershell
.\target\release\minisearch.exe index .\belgeler --out indeks.bin
```

Ara:

```powershell
.\target\release\minisearch.exe search "ters indeks nedir" --index indeks.bin -n 5
```

Web arayüzünü başlat:

```powershell
.\target\release\minisearch.exe serve --index indeks.bin --addr 127.0.0.1:8000
```

Tarayıcıda `http://127.0.0.1:8000`, JSON için `http://127.0.0.1:8000/api/search?q=bm25` adresini açın.

Kütüphane olarak kullanım:

```rust
use minisearch::Index;

let mut index = Index::new();
index.add("belge-1", "BM25", "https://example.com/bm25",
          "BM25, belge uzunluğunu hesaba katan bir sıralama fonksiyonudur.");

for hit in index.search("bm25 sıralama", 10) {
    println!("{:.4} {} {}", hit.score, hit.title, hit.url);
}
```

## Nasıl çalışıyor?

1. **Tokenize**: harf/rakam dizileri alınır, Türkçe'ye duyarlı küçük harfe çevrilir, durak kelimeler atılır.
2. **İndeksleme**: her terim için hangi belgede kaç kez geçtiği ters indekste tutulur.
3. **Sorgu**: sorgu terimleri için BM25 puanı hesaplanır; en yüksek `n` belge döner.

```
puan(t, d) = idf(t) * tf * (k1 + 1) / (tf + k1 * (1 - b + b * |d| / avgdl))
idf(t)     = ln(1 + (N - df + 0.5) / (df + 0.5))
```

İkili dosya biçimi `src/index.rs` içinde belgelenmiştir.

## Testler

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
```

## Sınırlamalar

- İndeks bellekte tutulur; çok büyük koleksiyonlar için uygun değildir.
- Kök bulma (stemming) yoktur: "kedi" ile "kediler" farklı terimdir.
- Noktasız `ı` / noktalı `i` katlaması yapılmaz.
- HTTP sunucusu basittir: her bağlantı tek istek işler, TLS yoktur, üretim ortamı için tasarlanmamıştır.
- Web tarayıcısı (crawler) bu sürümde yoktur; `minisearch-gui` yalnızca yerel dosyaları indeksler.

## Yol haritası

- [ ] Web tarayıcısı (önce HTTP, sonra `robots.txt` ve TLS)
- [ ] Türkçe kök bulma (stemmer)
- [ ] Konum (positional) indeksi ile ifade araması (`"tam ifade"`)
- [ ] İndeksi parça parça diske yazma (büyük koleksiyonlar)
- [ ] Sunucu için iş parçacığı havuzu ve zaman aşımı yönetimi

## Lisans

MIT, ayrıntılar için [LICENSE](LICENSE).
