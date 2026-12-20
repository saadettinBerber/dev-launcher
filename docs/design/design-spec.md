# dev-launcher arayüz tasarımı ve etkileşim tarifi

**19 Aralık 2026** · ArtCraft Launcher v0.21.0 derinlikli/aralıklı kart düzeni, `clean-artcraft-ui` tipografi kuralları ve `gpui-kit` Design Guides temel alınarak hazırlanmış Türkçe arayüz tasarımı. İlgili belgeler: [architecture.md](../architecture.md), [decision.md](../decision.md) ve [catalog.toml](../../catalog.toml).

## Dosyalar ve önizlemeler

| Dosya | Açıklama |
|---|---|
| [dev-launcher.figcraft](dev-launcher.figcraft) | 3 sayfa, 5 üst seviye frame ve 2 değişken koleksiyonu (`Tema`, `Vurgu` — toplam 15 değişken) içeren native FigCraft dosyası. |
| [01-ana-koyu-izgara.png](previews/01-ana-koyu-izgara.png) | Ana pencere — Koyu tema, derin tuval üzerinde aralıklı 2 sütunlu kart düzeni (`20 px` yatay / `18 px` dikey boşluk) ve üst çubukta `Önkoşullar 3/4` göstergesi. |
| [02-ana-acik-tablo.png](previews/02-ana-acik-tablo.png) | Ana pencere — Açık tema, derin tuval üzerinde tek yükseltilmiş çerçeveli Tablo kartı (`Tema = Açık`). |
| [03-canli-log-ve-hata.png](previews/03-canli-log-ve-hata.png) | Çerçeveli Tablo üzerinde hata satırı ve altta ayrık Canlı Log çekmecesi. |
| [04-ayarlar-renk-yonetimi.png](previews/04-ayarlar-renk-yonetimi.png) | Ayarlar ekranı — aralıklı bölüm kartları, tek yerden **Görünüm ve Vurgu Rengi** seçimi, `sources/` dizini, otomatik güncelleme ve önkoşullar. |
| [05-tasarim-sistemi.png](previews/05-tasarim-sistemi.png) | Derinlik katmanları (`tuval / kart / iç`), 6 vurgu paleti, tipografi, bileşen durumları, araç amblemleri ve uygulama ikonu konsepti. |
| [08-rehber-koyu.png](previews/08-rehber-koyu.png) | Rehber ve SSS ekranı — Koyu tema, sol kategori şeridi, araç türleri özet kartı ve açılır/kapanır soru-cevap akordeonu. |
| [09-rehber-acik.png](previews/09-rehber-acik.png) | Rehber ve SSS ekranı — Açık tema ve aktif `git` araması (`3 / 12 SONUÇ`). |
| [10-hakkinda-guncelleme-kanali-koyu.png](previews/10-hakkinda-guncelleme-kanali-koyu.png) | Ayarlar → Hakkında — Koyu tema, `Güncelleme Kanalı` seçici (`Kararlı (Release)` / `Geliştirme (main)`) ve `main` kanalında `GÜNCELLEME VAR` durumu. |
| [11-hakkinda-guncelleme-kanali-acik.png](previews/11-hakkinda-guncelleme-kanali-acik.png) | Ayarlar → Hakkında — Açık tema, `Kararlı (Release)` kanalında `GÜNCEL` durumu ve alt kartta `Geliştirme (main)` karşılaştırması. |

## 1. Kullanıcı görevi ve kapsam

- **Ana görev:** Kişisel 8 GitHub aracının (`kb`, `notion-page`, `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns`, `dsh-bridge`, `check-it`) kurulum/güncelleme durumunu tek pencerede görmek, tek tıkla kurmak/güncellemek ve `auto_update` tercihlerini yönetmek.
- **Başarı ölçütü:** Her aracın durumu (`GÜNCEL`, `GÜNCELLEME VAR`, `DERLENİYOR`, `KURULU DEĞİL`, `ÖNKOŞUL EKSİK`, `HATA`), mevcut/uzak commit `SHA` bilgisi ve ilgili eylemi hover'a gerek kalmadan net görünür.
- **Kapsam dışı:** Sistem tepsisi (`tray`), üçüncü parti araçlar ve GitHub Releases yönetimi.

## 2. Derinlik algısı ve görsel dil

- **İki katmanlı yüzey ayrımı + iç kontrol katmanı:** Yapışık 1 px hücreler yerine, koyu/nötr bir ana tuval (`yuzey/tuval`) üzerinde ince kenarlı (`sinir/ince`), net aralıklı yükseltilmiş kartlar (`yuzey/kart`, `4 px` köşe yarıçapı) ve kart içi gömülü kontroller (`yuzey/ic`) kullanılır. Gölge yerine ton farkı ve ince kenarlıkla derinlik sağlanır.
- **Kart aralığı ve nefes alanı:** 2 sütunlu ızgarada kartlar arasında `20 px` yatay ve `18 px` dikey boşluk vardır. 7 araçtan sonra kalan boşluk doldurma kutusuyla değil, sakin iki satırlık özet yazıyla bırakılır.
- **Önkoşulların doğru yeri:** Ana ızgaranın altındaki büyük önkoşul/özet bloğu kaldırıldı. Önkoşullar artık üç sade yerde yaşar:
  1. Üst çubuğun sağında kompakt **`Önkoşullar 3/4`** durum düğmesi (eksik araç varsa kırmızı nokta; tıklanınca *Ayarlar → Sistem Önkoşulları* bölümünü açar).
  2. İlgili aracın kartında (`DSH Bridge`) satır içi uyarı (`dsh komutu PATH içinde bulunamadı. Kurduktan sonra yeniden tara.`).
  3. Detaylı liste ve tarama komutu: **Ayarlar → Sistem Önkoşulları**.
- **Okuma ve tarama ayrımı:**
  - Başlık, açıklama ve düğmeler: **Inter** (orantılı, doğal cümle düzeni).
  - Kısa teknik etiketler, rozetler, commit `SHA` ve log çıktısı: **Menlo** (`BÜYÜK HARF`, hafif harf aralığı `0.8–1.0 px`).
- **Eylem önceliği:** Ana eylemler (`Tümünü Güncelle`, `Güncelle`, `Kur`) yüksek kontrastlı **dolu** (`solid`), ikincil kart eylemleri (`Yeniden Kur`, `Eşitle`, `Logu Gör`) **gömülü çerçeveli** (`inset`), iptal/kapatma **hayalet** (`ghost`), kurtarma (`Yeniden Tara`, `Yeniden Dene`) **tehlike çerçeveli** (`danger`) stilindedir.

## 3. Tek yerden renk ve tema yönetimi

Renkler tek kaynakta tanımlıdır; `D5` (`launcher-app`) bileşenlerinde ham hex değeri kullanılmaz, tüm yüzeyler `cx.theme()` semantik token'larını okur.

### FigCraft değişken koleksiyonları (`dev-launcher.figcraft`)

1. **`Tema` (`Koyu` / `Açık`):**
   - `yuzey/tuval`: `#0B0C10` / `#EEEDE9` — Ana pencere arka planı (derin zemin)
   - `yuzey/kart`: `#13151B` / `#FFFFFF` — Kartlar, üst çubuk, alt durum şeridi ve çerçeveli tablo
   - `yuzey/ic`: `#191C24` / `#E7E5DF` — Arama kutusu, girdiler, `inset` düğmeler, tablo başlığı
   - `yuzey/hover`: `#1E222C` / `#F5F4F0` — Aktif sekme, seçili satır, hover kart yüzeyi
   - `sinir/ince`: `#252834` / `#D6D4CE` — 1 px kart ve kontrol kenarlıkları
   - `metin/ana`: `#F2F1EE` / `#101014`
   - `metin/ikincil`: `#989CA8` / `#55555F`
   - `dugme/ana-zemin`: `#F2F1EE` / `#101014`
   - `dugme/ana-metin`: `#0B0C10` / `#F2F1EE`
   - `durum/basari`: `#3FD6B8` / `#0A7563`
   - `durum/uyari`: `#FFC14D` / `#8A5800`
   - `durum/hata`: `#FF6259` / `#B3261E`

2. **`Vurgu` (`Mavi`, `Zümrüt`, `Kehribar`, `Mercan`, `Mor`, `Grafit`):**
   - `vurgu/dolgu`: Aktif sekme alt çizgisi, hover/seçili kart kenarlığı, aktif anahtar ve ilerleme çubuğu.
   - `vurgu/metin-koyu` / `vurgu/metin-acik`: Küçük etiket ve klavye odağında yüksek kontrastlı yazı rengi (hedef ≥ `4,5:1`).

## 4. Ekran yapısı ve okuma sırası

1. **Üst genel çubuk (`54 px`, `yuzey/kart`):** Sol — `dev-launcher` amblemi + `Araçlar` / `Ayarlar` / `Rehber` sekmeleri · Orta — `Araç ara…` (Rehber ekranında `Soru veya kavram ara…`, `Cmd+K`) · Sağ — `Önkoşullar 3/4` durum düğmesi, `Canlı Log` aç/kapa düğmesi ve (Linux istemci kenarlıklı pencere / Windows üzerinde) `1 px` dikey ayırıcı arkasında kompakt pencere kontrolleri (`Küçült`, `Büyüt / Geri Yükle`, `Kapat`). Kontroller beklemede sade düşük opaklıkta (`0.35`) görünür; üst çubuk (`dev-launcher` alanı) üzerine gelindiğinde `yuzey/ic` kapsayıcı ve tam opaklıkla (`1.0`) belirginleşir. Boş başlık alanı ve `dev-launcher` markasından sürükleme pencereyi taşır (`start_window_move`), çift tıklama büyüt/küçült (`zoom_window`) yapar; Linux'ta sağ tık sistem pencere menüsünü açar. `Kapat` hover durumunda `durum/hata` zemini üzerinde yüksek kontrastlı simgeyle ayrışır. macOS yerel trafik ışıklarını korur.
2. **Alt araç çubuğu (`yuzey/tuval` üzerinde):** Sol — filtre şeridi (`Tümü 7`, `Yüklü 5`, `Eksik 2`, `Güncelleme Var 1`, aktif olanda 2 px vurgu alt çizgisi) · Sağ — `Kontrol Et`, `Tümünü Güncelle`, `Izgara | Tablo` seçici.
3. **Aralıklı 2 sütunlu kart ızgarası (`01`):** Her kartta (`544×186 px`) `52×52` tür renkli monogram amblem (`KB`, `NP`, `CS`, `LD`, `CP`, `SC`, `DB`), başlık + tek satır açıklama, sağ üstte durum rozeti + `···` menüsü, sağda `Mevcut/Yeni · SHA`, altta `Oto güncel` anahtarı ve geniş eylem düğmesi (`230×34 px`).
4. **Çerçeveli Tablo görünümü (`02`):** Tüm 7 satır tek yükseltilmiş kart (`yuzey/kart`) içinde 1 px yatay ayırıcılarla ve aynı dikey eksenlerde hizalanır; altında gereksiz özet kutusu yoktur.
5. **Canlı Log çekmecesi (`03`):** Çerçeveli tablonun altında ayrı yükseltilmiş kart olarak açılır (`#08090C` iç log alanı, `Kopyala`, `Temizle`, `Kapat`).
6. **Ayarlar ekranı (`04`):** Üstte `Ayarlar` sekmesi aktif; sağda `16 px` aralıklı 4 kart (*Görünüm ve Vurgu Rengi*, *Kaynak Dizini (`sources/`)*, *Otomatik Güncelleme*, *Sistem Önkoşulları*).
7. **Rehber ve SSS ekranı (`08`–`09`):** Üstte `Rehber` sekmesi aktif; solda kategori listesi ve kısayol ipuçları (`Cmd+K`, `Esc`), sağda başlık kartı, araç türleri özet kartı (`CB`, `KR`, `ST`, `CC`) ve açılır/kapanır soru-cevap akordeonu.

## 5. Etkileşim, klavye ve durum geçişleri

- **Klavye akışı:** `Cmd+K` arama alanına odaklanır. `Tab` sırası üst çubuk → filtreler → kart/satır eylemleri → alt durum şeridi şeklindedir. Odak, hover ve seçimden ayrı olarak **2 px vurgu halkasıyla** gösterilir. `Escape` açılır logu/menüyü kapatıp odağı tetikleyene döndürür.
- **Dürüst ilerleme:** `git pull --ff-only` ve `cargo install --locked --force` gibi toplam boyutu bilinmeyen işlemlerde yüzde uydurulmaz; aşama komutu + **3 px belirsiz çizgi** (`indeterminate`) kullanılır.
- **Yerinde hata ve kurtarma:** Hata mesajı (`git pull --ff-only` kod 128 veya `dsh` eksikliği) ve kurtarma eylemi (`Yeniden Dene`, `Yeniden Tara`) ilgili kart/satır içinde kalıcıdır.
- **Dar pencere davranışı:** Pencere daraldığında ızgara `2 → 1` sütuna düşer; üst çubuktaki arama ve eylemler etiketlerini küçültmek yerine esner veya ikincil satıra geçer; yalnızca kart/tablo alanı kendi içinde kaydırılır.

## 6. Önerilen kabul kontrolleri (`D5` doğrulaması için)

| Senaryo | Başlangıç | Kullanıcı eylemi | Beklenen sonuç |
|---|---|---|---|
| Derinlik ve tema geçişi | Koyu tema, Mavi vurgu | Ayarlar'dan `Açık` + `Zümrüt` seç | Tuval, kart ve iç kontrol ayrımı iki temada da okunaklı kalır; tüm vurgu noktaları anında güncellenir. |
| Üst çubuk önkoşul kısayolu | `dsh` `PATH` içinde yok | Üst çubuktaki `Önkoşullar 3/4` düğmesine tıkla | Doğrudan `Ayarlar → Sistem Önkoşulları` bölümü açılır; `dsh` satırı `EKSİK` görünür. |
| Bilinmeyen ilerleme | `clean-skillcraft` güncel değil | `Güncelle` düğmesine tıkla | `DERLENİYOR` rozeti, aşama metni ve 3 px belirsiz çizgi görünür; uydurma `%` gösterilmez; `Logu Gör` ve `İptal` hizalı kalır. |
| Kontrast kontrolü | Açık ve Koyu tema | Tüm vurgu paletlerinde küçük etiketleri ölç | Metin/arka plan oranı ≥ `4,5:1` hedefini karşılar (`D5` tema testlerinde doğrulanacaktır). |

> **Durum notu:** `dev-launcher.figcraft` ve 5 adet 2× PNG önizlemesi görsel olarak doğrulandı. Kontrast oranları, canlı klavye odağı ve `rem` ölçekleme testleri `D5` (`launcher-app`) aşamasında gerçek pencerede ölçülecektir.
