# minisearch-rs

Rust ile **sıfırdan** yazılmış, **sıfır dış bağımlılıklı** küçük bir arama motoru. Yalnızca Rust standart kütüphanesi kullanılır.

İçerdikleri:

- **Tokenizer**: Türkçe'ye duyarlı küçük harf dönüşümü (`İ` → `i`) ve Türkçe/İngilizce durak kelime listesi.
- **Ters indeks** (inverted index): terim → belge ve frekans eşlemesi.
- **BM25** sıralaması (`k1 = 1.5`, `b = 0.75`).
- **Alıntı (snippet)**: sonuçta sorgu terimlerinin geçtiği yerin kısa önizlemesi.
- **İkili indeks dosyası**: kendi biçimimizle kaydet / yükle; bozuk dosyaları reddeder.
- **HTML ayrıştırıcı**: başlık ve görünür metin; `script`, `style` içerikleri atlanır.
- **Tarayıcı** (`minisearch-browser`, yalnızca Windows): sekmeler, adres çubuğu ve geri/ileri/yenile; sayfaları Windows'un WebView2 (Edge) motoru çizer. Derleme: `cargo build --release --features browser --bin minisearch-browser`.
- **Masaüstü penceresi** (`minisearch-gui`, egui ile): arama, klasör ekleme ve sonuç listesi. Varsayılan derleme bağımlılıksızdır; GUI yalnızca `--features gui` ile derlenir.
- **HTTP arayüzü** (`minisearch serve`): `std::net::TcpListener` ile, `/search?q=...` ve JSON için `/api/search?q=...`.

## Hazır programı indirin (Rust gerekmez)

[Releases](https://github.com/alpokurtul/minisearch-rs/releases) sayfasından işletim sisteminize uygun dosyayı indirin:

- Windows: `minisearch-gui-windows-x64.exe` (masaüstü penceresi), `minisearch-windows-x64.exe` (komut satırı)
- Linux: `minisearch-gui-linux-x64`, `minisearch-linux-x64`
- macOS (Apple Silicon): `minisearch-gui-macos-arm64`, `minisearch-macos-arm64`

Windows'ta `minisearch-gui-windows-x64.exe` dosyasına çift tıklayın. Açılan pencereden klasör ekleyip arama yapabilirsiniz; sonuca tıklayınca dosya açılır.

Komut satırından da kullanabilirsiniz:

```bat
minisearch-windows-x64.exe index belgelerim --out indeks.bin
minisearch-windows-x64.exe search "aranacak kelime" --index indeks.bin
```

Windows, indirilen dosyayı tanımadığı için uyarı verebilir (SmartScreen). Dosyayı kendiniz derlemek isterseniz aşağıdaki Kurulum bölümüne bakın.

## Kurulum

Rust 1.75+ gerekir.

```bash
git clone https://github.com/alpokurtul/minisearch-rs.git
cd minisearch-rs
cargo build --release
./target/release/minisearch --help
```

## Boyut

Hafiflik bu projenin temel hedefidir:

- Release binary: yaklaşık **430 KB** (`opt-level = "z"`, LTO, `strip`, `panic = "abort"`)
- Bağımlılık: **yok**, yalnızca Rust standart kütüphanesi
- Çalışma zamanı belleği: indeks boyutuna bağlıdır, ek bir önbellek yoktur

## Kullanım

**Masaüstü penceresi:** `minisearch-gui` programını çalıştırın. Klasör yolunu yazıp "Klasörü ekle" deyin, sonra arama kutusuna kelime yazın.

Klasördeki belgeleri indeksle (`.txt`, `.md`, `.rst`, `.html`, `.htm`; özyinelemeli):

```bash
minisearch index ./belgeler --out indeks.bin
```

Ara:

```bash
minisearch search "ters indeks nedir" --index indeks.bin -n 5
```

Web arayüzünü başlat:

```bash
minisearch serve --index indeks.bin --addr 127.0.0.1:8000
# tarayıcıda: http://127.0.0.1:8000
# JSON:       http://127.0.0.1:8000/api/search?q=bm25
```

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

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## Sınırlamalar

- İndeks bellekte tutulur; çok büyük koleksiyonlar için uygun değildir.
- Kök bulma (stemming) yoktur: "kedi" ile "kediler" farklı terimdir.
- Noktasız `ı` / noktalı `i` katlaması yapılmaz.
- HTTP sunucusu basittir: her bağlantı tek istek işler, TLS yoktur, üretim ortamı için tasarlanmamıştır.
- Web tarayıcısı (crawler) bu sürümde yoktur. `minisearch-gui` yalnızca yerel dosyaları indeksler; web sayfalarını açan tarayıcı ayrı bir programdır (`minisearch-browser`).
- Tarayıcı yalnızca Windows'ta çalışır ve WebView2 gerektirir (Windows 10/11'de genelde yüklüdür).

## Yol haritası

- [ ] Web tarayıcısı (önce HTTP, sonra `robots.txt` ve TLS)
- [ ] Türkçe kök bulma (stemmer)
- [ ] Konum (positional) indeksi ile ifade araması (`"tam ifade"`)
- [ ] İndeksi parça parça diske yazma (büyük koleksiyonlar)
- [ ] Sunucu için iş parçacığı havuzu ve zaman aşımı yönetimi

## Lisans

MIT, ayrıntılar için [LICENSE](LICENSE).
