# dev-launcher

Bu dosya, depo içindeki kalıcı mühendislik yaklaşımını, çalışma sınırlarını ve Rust skill akışını tanımlar.

## Belgeler ve kararlar (`docs/`)

---

**Yeni bir işe başlamadan önce `docs/` altındaki güncel belgeleri kontrol et.**

- Proje kararları, açık işler, mimari yaklaşım, araştırma notları ve arayüz tasarım tarifleri `docs/` altında tutulur.

- Belgeler arasında çelişki görürsen varsayım yapma; önce kullanıcıyla netleştir.

- Yönetilen araç listesi depo kökündeki `catalog.toml` dosyasından okunur.

## Mimari ve crate yaklaşımı

---

**Sorumlulukları olabildiğince ayrı ve dar kapsamlı Cargo crate'leri olarak ayır.**

- Bu ayrım derleme hızını, bağımsız test edilebilirliği ve paralel worktree çalışmasını korur.

- İş mantığı, işletim sistemi yolları, durum yönetimi ve kurulum motoru arayüzden bağımsız saf Rust crate'lerinde yaşar; UI çerçevesi bağımlılığı yalnızca uygulama kabuğunda (`launcher-app`) bulunur.

- Bağımlılıklar tek yönde aşağı akar; çekirdek crate'ler arayüz katmanını bilmez.

- Yeni bir crate, trait veya dış bağımlılık eklemeden önce karşılayacağı somut ihtiyacı doğrula.

## Arayüz ve yerel güvenlik sınırları

---

**Arayüz değişikliklerinde güncel tasarım tarifini ve UI kitinin kendi rehberlerini esas al.**

- `gpui-kit` ve `gpui-kit-design-guides` kurallarına uy; API'leri tahmin etme, kaynaktan doğrula.

- Ekran tasarım tarifi, görsel dil ve etkileşim kararlarında güncel `docs/design/design-spec.md` ile birlikte `clean-artcraft-ui` (`artcraft-ui-design` ve `ui-design-principles`) skill'lerini esas al.

- Bileşen kodlarına ham renk değeri gömme; tema ve vurgu renklerini tek tema katmanından oku.

- Uygulamanın kendi `sources/` dizini tam yönetimlidir (`--force`, `cargo clean`, kaldırma). Kullanıcının elle tanımladığı veya keşifle eklediği ve `origin` adresi araç tanımıyla eşleşen harici git dizinleri ise yalnızca **yıkıcı olmayan** biçimde yerinde güncellenebilir: çalışma ağacı temiz ve beklenen daldaysa `git fetch` + `git merge --ff-only`, ardından aracın kurulum adaptörü (`cargo clean` çalıştırmadan ve harici dizini asla silmeden).

- Platform farklarını (yollar, önkoşullar, bağlantılar) dar platform sınırında izole et.

## Geliştirme kaynakları

---

**Tasarım, uygulama ve inceleme kararlarında ilgili kaynağı kullan; yerel araç (`kb` veya `rust-check`) kurulu değilse bunu eksiklik olarak not et, kural uydurma.**

| Kaynak | Erişim | Ne zaman kullanılır? |
|---|---|---|
| `kb` (`knowledge-bank`) | `kb coding-principles list [count]`, `search "<metin>" [count]`, `show <id> [--full]` (`--json` ve `kb tools` destekler) | İlke bankasını dosya yolu tahmin etmeden sorgulamak gerektiğinde |
| `coding-principles` | `kb` üzerinden `coding-principles` bankası | Mimari, adlandırma, soyutlama, test ve refactoring kararlarını gerekçelendirirken |
| *Effective Rust* | Kitap maddeleri (ör. Item 25–26) ve değişen kodda `rust-check` | Crate sınırları, `feature` seçimi, sahiplik/ödünç alma, hata türü ve API tasarımında |
| `rust-development` | Proje dışındaki rehber (`docs/clean-code.md`, `docs/google-rust.md`, `docs/proje-yapisi.md`) | Örnek desenler, API inceleme tercihleri ve paket sınırı karşılaştırmalarında |
| `gpui-kit` | `gpui-kit` ve `gpui-kit-design-guides` skill belgeleri | Yalnızca `launcher-app` ekran, bileşen, tema ve yerleşim kararlarında |
| `clean-artcraft-ui` | `saadettinBerber/clean-artcraft-ui` deposu (`artcraft-ui-design` ve `ui-design-principles` skill'leri) | Masaüstü ekran tasarım tarifi, ArtCraft görsel dili, tipografi ve etkileşim kararlarında |

## Rust skill akışı

---

**Değişikliğin bulunduğu adıma göre `clean-skillcraft` içindeki ilgili Rust skill'ini kullan; ayrıntılı uygulama kuralları ilgili skill dosyasındadır.**

| Aşama | Skill | Ne yapar? |
|---|---|---|
| Yönlendirme | `rust-next-step` | Değişikliğin nerede durduğunu ve sırada hangi skill'in olduğunu söyler; önerip durur. |
| Araştırma ve tasarım | `rust-thinking-before-coding` | Kodu, testleri ve proje kaynaklarını inceler; iş mantığını kontrol edip tasarım önerir. |
| Planlama | `rust-planner` | İş sırası, Green denetimleri ve zorunlu `R<n>` refactor noktalarıyla kompakt bir plan hazırlar; onay için durur. |
| Plan inceleme | `rust-plan-review` | Planı bağımsız inceleyicilerle dosya değiştirmeden kaynaklar, worktree, kabul testleri ve refactor açısından denetler. |
| Koordinasyon | `rust-orchestrator` | Onaylı planı seçili worktree ve çatışma kuralına göre doğrulama ve birleştirmeye kadar yönetir. |
| TDD: Red | `rust-developer` | Değişiklik öncesi beklenen başarısızlığı kanıtlayan davranışı ve testi yazar; `test(<kapsam>): ...` ile kaydeder. |
| TDD: Green | `rust-developer` | Onaylı tasarımı uygulayıp testi geçirir; ilgili testler ve `rust-check` birlikte geçmeden `feat`/`fix` commit'i atmaz. |
| TDD: Refactor | `rust-refactoring` | Yeşil testler üzerinde üretim ve test kodunu planlı `R<n>` noktasında birlikte iyileştirir; değişiklik varsa `refactor(<kapsam>): ...` atar. |
| Belgesiz okuma (planlandıysa) | `clean-code-test-readability` | Refactor sonrası planı görmeyen okuyucu gözüyle davranışın test ve koddan anlaşılırlığını kontrol eder. |

- `rust-developer` ardışık işte Red ve Green'i birlikte, paralel düzende ise rol bazlı devirle yürütür. Her yolculuk veya dilim plandaki bir `R<n>` refactor noktasına bağlanır; kapsanmamış ya da bekleyen refactor varken iş kapatılmaz.

- Ortak Clean Code kuralları ve test/refactoring ilkeleri gerektiğinde `clean-code-*` skill'lerinden desteklenir.

- Arayüz ekran tasarımı ve görsel dil kararları için `clean-artcraft-ui` (`artcraft-ui-design`, `ui-design-principles`), `launcher-app` bileşen ve uygulama kararları için `gpui-kit` ile `gpui-kit-design-guides` birlikte uygulanır.

## Geliştirme süreci ve Git disiplini

---

**Değişiklikleri küçük, test güdümlü ve kendi başına incelenebilir adımlarla ilerlet.**

- Çekirdek davranışı UI açmadan birim ve geçici yerel git repo testleriyle doğrula.

- Bağımsız işlerde paralel worktree kullan; dal ve worktree adlarını açık ve konuya özel seç (`feat/...`, `fix/...`, `refactor/...`). Dal veya worktree adlarında kullanıcı adı yer almaz; iş kimlikleri (`D<n>-...`) yalnızca karar ve plan belgelerinde kullanılır. Bu kural, genel skill varsayılanlarına göre önceliklidir.

- Commit mesajlarını Conventional Commits biçiminde tut (en çok 72 karakter, sonda nokta yok).

## Doğrulama

---

**Geliştirme sırasında değişen kodu `rust-check` ile denetle; çıkan hataları ve uyarıları düzeltmeden ilerleme.**

- Geliştirme adımlarında `rust-check` çalıştırarak değişen satırlardaki hataları ve uyarıları hemen gider.

- Refactoring sırasında veya çok adımlı bir TDD sürecinin ardından etkilenen tüm dosyaları görmek için `rust-check --class` veya `rust-check --since <commit>` (gerekirse `--strict`) kullan.

**Her değişiklik sonunda depo kökünde şu dört kontrolün hatasız ve uyarısız geçtiğini doğrula.**

- `cargo check --locked`

- `cargo fmt --all -- --check`

- `cargo clippy --locked --all-targets -- -D warnings`

- `cargo test --locked`
