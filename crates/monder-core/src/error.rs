use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MonderError {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to parse .mond JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Unsupported .mond schema version {found} (max supported: {max_supported})")]
    UnsupportedSchema { found: u32, max_supported: u32 },

    #[error("File exceeds safety limit ({label}: {actual} > {max})")]
    LimitExceeded {
        label: &'static str,
        actual: usize,
        max: usize,
    },

    #[error("Invalid or unsafe SVG input: {0}")]
    InvalidSvg(String),
}
