use std::path::PathBuf;

use launcher_installer::InstallError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SelfUpdateError {
    #[error("Geçersiz sürüm bilgisi '{raw}': {reason}")]
    InvalidVersion { raw: String, reason: String },

    #[error("HTTP hatası: {0}")]
    Http(String),

    #[error("SHA256SUMS.txt içinde '{asset}' özeti bulunamadı")]
    ChecksumMissing { asset: String },

    #[error("SHA-256 doğrulaması başarısız ({asset}): beklenen {expected}, bulunan {actual}")]
    ChecksumMismatch {
        asset: String,
        expected: String,
        actual: String,
    },

    #[error("Geçersiz arşiv: {0}")]
    ArchiveInvalid(String),

    #[error("İkili dosya bulunamadı: {0}")]
    BinaryNotFound(String),

    #[error("İkili dosya dizinine yazma izni yok: {}", path.display())]
    PermissionDenied { path: PathBuf },

    #[error("İkili dosya değiştirilemedi: {0}")]
    ReplaceFailed(String),

    #[error("Yeni sürüm yeniden başlatılamadı: {0}")]
    RestartFailed(String),

    #[error("Eksik önkoşul: {0}")]
    MissingPrerequisite(String),

    #[error(transparent)]
    Install(#[from] InstallError),

    #[error("Güncelleme kullanıcı tarafından iptal edildi")]
    Cancelled,

    #[error("Dosya işlemi başarısız ({}): {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
