# dev-launcher

Bu dosya, depo içindeki kalıcı mühendislik yaklaşımını ve çalışma sınırlarını tanımlar.

## Belgeler ve kararlar (`docs/`)

- Proje kararları, açık işler, mimari yaklaşım, araştırma notları ve arayüz tasarım tarifleri `docs/` altında tutulur.
- Yeni bir işe başlamadan önce `docs/` altındaki güncel karar ve tasarım belgelerini kontrol et; çelişki görürsen varsayım yapma, netleştir.
- Yönetilen araç listesi depo kökündeki `catalog.toml` dosyasından okunur.

## Mimari ve crate yaklaşımı

- Sorumlulukları olabildiğince ayrı ve dar kapsamlı Cargo crate'leri olarak ayır; bu ayrım derleme hızını, bağımsız test edilebilirliği ve paralel worktree çalışmasını korur.
- İş mantığı, işletim sistemi yolları, durum yönetimi ve kurulum motoru arayüzden bağımsız saf Rust crate'lerinde yaşar; UI çerçevesi bağımlılığı yalnızca uygulama kabuğunda (`launcher-app`) bulunur.
- Bağımlılıklar tek yönde aşağı akar; çekirdek crate'ler arayüz katmanını bilmez.
- Yeni bir crate, trait veya dış bağımlılık eklemeden önce karşılayacağı somut ihtiyacı doğrula.

## Arayüz ve yerel güvenlik sınırları

- Arayüz değişikliklerinde `docs/` altındaki güncel tasarım tarifini ve kullanılan UI kitinin kendi kural rehberlerini (`gpui-kit`, `gpui-kit-design-guides`) esas al; API'leri tahmin etme, kaynaktan doğrula.
- Bileşen kodlarına ham renk değeri gömme; tema ve vurgu renklerini tek tema katmanından oku.
- Uygulama yalnızca kendi yönettiği kaynak, ayar ve bağlantı alanlarına yazar; kullanıcının kendi geliştirme klasörlerine veya mevcut gerçek dosya/dizinlerine dokunmaz.
- Platform farklarını (yollar, önkoşullar, bağlantılar) dar platform sınırında izole et.

## Geliştirme süreci ve Git disiplini

- Planlama, geliştirme ve refactoring adımlarında ilgili Clean Code ve Rust skill setlerinden (`rust-thinking-before-coding`, `rust-planner`, `rust-developer`, `rust-refactoring`, `rust-orchestrator`, `clean-code-*`) yararlan.
- Değişiklikleri küçük, test güdümlü ve kendi başına incelenebilir adımlarla ilerlet; çekirdek davranışı UI açmadan birim ve geçici yerel git repo testleriyle doğrula.
- Bağımsız işlerde paralel worktree kullan; dal ve worktree adlarını açık ve konuya özel seç (`feat/...`, `fix/...`, `refactor/...`). Dal veya worktree adlarında kullanıcı adı yer almaz.
- Commit mesajlarını Conventional Commits biçiminde tut (en çok 72 karakter, sonda nokta yok).

## Doğrulama

Her değişiklik sonunda depo kökünde şu dört kontrolün hatasız ve uyarısız geçtiğini doğrula:

- `cargo check --locked`
- `cargo fmt --all -- --check`
- `cargo clippy --locked --all-targets -- -D warnings`
- `cargo test --locked`
