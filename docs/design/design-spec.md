# dev-launcher arayüz tasarımı ve etkileşim tarifi

**19 Aralık 2026** · `clean-artcraft-ui` (endüstriyel minimalizm) ve `gpui-kit` Design Guides kurallarına göre hazırlanmış Türkçe arayüz tasarımı. İlgili belgeler: [architecture.md](../architecture.md), [decision.md](../decision.md) ve [catalog.toml](../../catalog.toml).

## Dosyalar ve önizlemeler

| Dosya | Açıklama |
|---|---|
| [dev-launcher.figcraft](dev-launcher.figcraft) | 3 sayfa, 5 üst seviye frame ve 2 değişken koleksiyonu (`Tema`, `Vurgu`) içeren native FigCraft dosyası. |
| [01-ana-koyu-izgara.png](previews/01-ana-koyu-izgara.png) | Ana pencere — Koyu tema, 3 sütunlu ortak çizgili Izgara (Grid) görünümü. |
| [02-ana-acik-tablo.png](previews/02-ana-acik-tablo.png) | Ana pencere — Açık tema, hizalı sütunlu Tablo görünümü. |
| [03-canli-log-ve-hata.png](previews/03-canli-log-ve-hata.png) | Hata satırı ve açılır alt Canlı Log çekmecesi. |
| [04-ayarlar-renk-yonetimi.png](previews/04-ayarlar-renk-yonetimi.png) | Ayarlar ekranı — tek yerden Tema & Vurgu rengi yönetimi, `sources/` dizini ve önkoşullar. |
| [05-tasarim-sistemi.png](previews/05-tasarim-sistemi.png) | Renk/tema tokenları, tipografi, bileşen durumları ve uygulama ikonu konsepti. |

## 1. Kullanıcı görevi ve kapsam

- **Ana görev:** Kişisel 7 GitHub aracının (`kb`, `notion-page`, `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns`, `dsh-bridge`) kurulum/güncelleme durumunu tek pencerede görmek, tek tıkla kurmak/güncellemek ve `auto_update` tercihlerini yönetmek.
- **Başarı ölçütü:** Her aracın durumu (`GÜNCEL`, `GÜNCELLEME VAR`, `DERLENİYOR`, `KURULU DEĞİL`, `ÖNKOŞUL EKSİK`, `HATA`), mevcut/uzak commit `SHA` bilgisi ve ilgili aksiyonu hover'a gerek kalmadan görünür.
- **Kapsam dışı:** Sistem tepsisi (`tray`), üçüncü parti araçlar ve GitHub Releases yönetimi.

## 2. Görsel dil (ArtCraft endüstriyel minimalizm)

- **Sürekli yüzey ve 1 px ortak sınırlar:** Düz nötr yüzeyler, keskin köşeler (`0–2 px`) ve komşu hücre/paneller arasında tek mantıksal piksel ortak çizgi (`sinir/ince`). Gölge yalnızca geçici katmanlarda (menü, diyalog) kullanılır.
- **Okuma ve tarama ayrımı:**
  - Başlık ve açıklamalar: **Inter** (orantılı, doğal cümle düzeni).
  - Kısa teknik etiketler, rozetler, commit `SHA` ve log çıktısı: **Menlo** (`BÜYÜK HARF`, hafif harf aralığı `0.8–1.0 px`). Örnek: `01 · CARGO_BIN` ve `GÜNCELLEME VAR` rozeti, doğal cümle düzenindeki *"Kurduktan sonra önkoşulları yeniden tara."* açıklamasıyla eşlenir.
- **Eylem önceliği:** Ana eylemler (`Tümünü Güncelle`, `Güncelle`, `Kur`) yüksek kontrastlı **dolu** (`solid`), ikincil eylemler (`Kontrol Et`, `Yeniden Kur`, `Ayarlar…`) **ince çerçeveli** (`outline`), ikincil iptal/kapatma eylemleri **hayalet** (`ghost`) stilindedir.
- **Durum rozetleri:** Dikdörtgen ve yalnızca gerçek durum bilgisini taşır; renk her zaman metin etiketiyle birlikte değişir.

## 3. Tek yerden renk ve tema yönetimi

Renkler tek kaynakta tanımlıdır; bileşen kodlarında (`D5` — `launcher-app`) ham hex değeri kullanılmaz, tüm yüzeyler `cx.theme()` semantik token'larını okur.

### FigCraft değişken koleksiyonları (`dev-launcher.figcraft`)

1. **`Tema` (`Koyu` / `Açık`):**
   - `yuzey/ana`: `#121316` / `#F2F1EE`
   - `yuzey/ic`: `#060607` / `#E9E8E4`
   - `yuzey/hover`: `#1A1C21` / `#E4E2DC`
   - `sinir/ince`: `#26282E` / `#D4D2CC`
   - `metin/ana`: `#F2F1EE` / `#101014`
   - `metin/ikincil`: `#9A9CA6` / `#55555F`
   - `dugme/ana-zemin`: `#FFFFFF` / `#101014`
   - `dugme/ana-metin`: `#0B0B0C` / `#F2F1EE`
   - `durum/basari`: `#3FD6B8` / `#0A7563`
   - `durum/uyari`: `#FFC14D` / `#8A5800`
   - `durum/hata`: `#FF6259` / `#B3261E`

2. **`Vurgu` (`Mavi`, `Zümrüt`, `Kehribar`, `Mercan`, `Mor`, `Grafit`):**
   - `vurgu/dolgu`: Aktif anahtar, seçili kenarlık, ilerleme çizgisi.
   - `vurgu/metin-koyu` / `vurgu/metin-acik`: Küçük etiket ve odak halkasında yüksek kontrastlı (hedef ≥ 4.5:1) yazı rengi; dolgu renginden bilinçli olarak ayrı tutulur.

### Uygulama eşlemesi (`settings.json` → `cx.theme()`)

- Kullanıcı **Ayarlar → Görünüm ve Renk** bölümünden tema modunu (`Sistem` / `Koyu` / `Açık`), hazır vurgu rengini veya özel hex değerini değiştirir.
- Seçim anında canlı önizleme şeridine (`DERLENİYOR`, `Oto güncel`, ilerleme çubuğu, `Odak`, `Güncelle`) ve tüm pencereye yansır, yerel `settings.json` dosyasına yazılır.
- FigCraft içinde bunu test etmek için `Ana Ekranlar` sayfasında `Tema` veya `Vurgu` koleksiyonunun modunu değiştirmek yeterlidir (`02-ana-acik-tablo` doğrudan `Tema = Açık` moduna bağlıdır).

## 4. Ekran yapısı ve okuma sırası

1. **Üst araç çubuğu (54 px):** Sol — `dev-launcher` amblemi ve adı · Orta — filtre şeridi (`Tümü 7`, `Yüklü 5`, `Eksik 2`, `Güncelleme Var 1`) · Sağ — görünüm seçici (`Izgara` / `Tablo`), `Kontrol Et`, `Tümünü Güncelle`, `Ayarlar…`.
2. **İçerik alanı:**
   - **Izgara görünümü:** 3 sütunlu ortak çizgili hücreler; 7 aracın ardından 2 sütuna yayılan `SİSTEM DURUMU VE YAPILANDIRMA` hücresi (önkoşul durumu, aktif `sources/` yolu ve tema/renk özeti).
   - **Tablo görünümü:** Zebra dolgu olmadan tek 1 px yatay çizgiler; `ARAÇ`, `TÜR`, `DURUM`, `COMMIT`, `OTO GÜNCEL`, `EYLEM` sütunları aynı dikey eksenlerde hizalanır.
3. **Alt durum şeridi (36 px):** Son kontrol saati, durum sayıları ve `Canlı Log ▴/▾` tetikleyicisi.
4. **Açılır Canlı Log çekmecesi (~296 px):** Seçili/etkin aracın komut çıktısını eş aralıklı monospace satırlarla gösterir; `Kopyala`, `Temizle`, `Kapat` eylemleri üst şeritte yer alır.
5. **Ayarlar görünümü:** Solda 240 px kategori menüsü, sağda *Görünüm ve Vurgu Rengi*, *Kaynak Dizini (`sources/`)*, *Otomatik Güncelleme* ve *Sistem Önkoşulları* bölümleri.

## 5. Etkileşim, klavye ve durum geçişleri

- **Klavye akışı:** `Tab` üst araç çubuğundan araç öğelerine ve alt durum şeridine sırayla ilerler. Klavye odağı, seçim ve hover'dan ayrı olarak **2 px vurgu halkasıyla** gösterilir. Ayarlar veya Canlı Log kapatıldığında (`Escape`) odak tetikleyen düğmeye döner.
- **İç içe tıklama:** Kart/satır içindeki `Oto güncel` anahtarı, `Logu Gör`, `İptal` veya `Yeniden Dene` yalnızca kendi hedefini etkiler; üst satır seçimini bozmaz.
- **Dürüst ilerleme:** `git pull --ff-only` ve `cargo install --locked --force` gibi toplam boyutu bilinmeyen işlemlerde yüzde **uydurulmaz**; aşama komutu + **3 px belirsiz çizgi** (`indeterminate`) kullanılır. Hareket azaltma tercihinde de durum metni tek başına anlaşılır kalır.
- **Yerinde hata ve kurtarma:** Hata mesajı (ör. `git pull --ff-only` kod 128 veya `dsh` eksikliği) ve kurtarma eylemi (`Yeniden Dene`, `Yeniden Tara`) bildirim kapandıktan sonra da ilgili aracın satırında/kartında kalıcıdır.
- **Dar pencere davranışı:** Izgara genişlik azaldıkça `3 → 2 → 1` sütuna düşer (`min ~320 px` hücre); üst araç çubuğundaki ikincil komutlar etiketlerini küçültmek yerine ikinci satıra geçer; yalnızca araç listesi veya log alanı kendi içinde kaydırılır.

## 6. Önerilen kabul kontrolleri (`D5` doğrulaması için)

| Senaryo | Başlangıç | Kullanıcı eylemi | Beklenen sonuç |
|---|---|---|---|
| Tek yerden renk değişimi | Koyu tema, Mavi vurgu | Ayarlar'da `Zümrüt` (veya özel hex) seç | Tüm rozetler, aktif anahtarlar, odak çizgisi ve ilerleme çubuğu anında güncellenir; yeniden açılışta korunur. |
| Bilinmeyen ilerleme | `clean-skillcraft` güncel değil | `Güncelle` düğmesine tıkla | `DERLENİYOR` rozeti, aşama metni ve 3 px belirsiz çizgi görünür; uydurma `%` gösterilmez; `İptal` ve `Logu Gör` hizalı kalır. |
| Hata ve kurtarma | `dsh` `PATH` içinde yok | Ana ekranı aç, ardından `dsh` kurup `Yeniden Tara` tıkla | `ÖNKOŞUL EKSİK` satırı nedenini yerinde gösterir; tarama sonrası durum ve eylem anında güncellenir. |
| Klavye ve odak | Ana ekran açık | Fare kullanmadan `Tab` ile `Ayarlar…` → `Enter` → `Escape` | Odak halkası her adımda görünür; `Escape` sonrası odak `Ayarlar…` düğmesine döner. |
| Kontrast kontrolü | Açık ve Koyu tema | Tüm vurgu paletlerinde küçük etiketleri ölç | Metin/arka plan oranı ≥ `4,5:1` hedefini karşılar (ölçüm `D5` tema testlerinde doğrulanacaktır). |

> **Durum notu:** `dev-launcher.figcraft` ve 2x PNG önizlemeleri görsel olarak doğrulandı. Kontrast oranları, canlı klavye odağı ve `rem` ölçekleme testleri `D5` (`launcher-app`) aşamasında gerçek pencerede ölçülecektir.
