use thiserror::Error;

/// One error type shared by every Aurea Studio crate.
///
/// The CLI maps [`CoreError::exit_code`] to the process exit code defined in
/// the product plan: 2 invalid input, 4 conversion/storage failure and
/// 5 missing runtime dependency.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("encrypted or DRM-protected file: {0}")]
    Encrypted(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("duplicate: {0}")]
    Duplicate(String),
    #[error("missing dependency: {0}")]
    MissingDependency(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("audio error: {0}")]
    Audio(String),
    #[error("import error: {0}")]
    Import(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("cancelled")]
    Cancelled,
}

impl CoreError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::MissingDependency(_) | Self::Network(_) => 5,
            Self::Storage(_) | Self::Audio(_) | Self::Io(_) => 4,
            Self::InvalidInput(_)
            | Self::UnsupportedFormat(_)
            | Self::Encrypted(_)
            | Self::NotFound(_)
            | Self::Duplicate(_)
            | Self::Import(_)
            | Self::Cancelled => 2,
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
