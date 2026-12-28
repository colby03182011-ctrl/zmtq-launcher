use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("bad JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("hash mismatch for {path}: expected {expected}, got {actual}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("HTTP {status} from {url}")]
    Status { status: u16, url: String },
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error("profile already exists: {0}")]
    ProfileExists(String),
    #[error("Minecraft version not found: {0}")]
    VersionNotFound(String),
    #[error("no compatible version of {project} for Minecraft {game_version} ({loader})")]
    NoCompatibleVersion {
        project: String,
        game_version: String,
        loader: String,
    },
    #[error("{project} is incompatible with {other}")]
    Incompatible { project: String, other: String },
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("no suitable Java {0} runtime found")]
    JavaNotFound(u32),
    #[error("invalid input: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Attach a path to an io::Error.
pub trait IoContext<T> {
    fn at(self, path: impl AsRef<std::path::Path>) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: impl AsRef<std::path::Path>) -> Result<T> {
        self.map_err(|source| Error::Io {
            path: path.as_ref().display().to_string(),
            source,
        })
    }
}
