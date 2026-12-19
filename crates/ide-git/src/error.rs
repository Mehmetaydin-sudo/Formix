use thiserror::Error;

#[derive(Debug, Error)]
pub enum GitError {
    #[error("Sistemde 'git' komutu bulunamadı. Lütfen Git kurun ve PATH'e ekleyin.")]
    GitNotInstalled,

    #[error("Bu klasör bir Git deposu değil.")]
    NotARepository,

    #[error("Git komutu başarısız ({command}): {stderr}")]
    CommandFailed { command: String, stderr: String },

    #[error("Dosya / G/Ç hatası: {0}")]
    Io(#[from] std::io::Error),
}
