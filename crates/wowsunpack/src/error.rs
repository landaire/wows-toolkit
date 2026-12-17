use thiserror::Error;

#[derive(Debug, Error)]
pub enum GameDataError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[cfg(feature = "vfs")]
    #[error(transparent)]
    Vfs(#[from] vfs::VfsError),
    #[error("Unexpected GameParams data type")]
    InvalidGameParamsData,
    #[error(transparent)]
    Pickle(#[from] pickled::Error),
    #[error(transparent)]
    FileTree(#[from] crate::data::idx::IdxError),
    #[error("Build {build} not found in game directory")]
    BuildNotFound { build: u32 },
    #[error("replay version carries no build number")]
    BuildUnknown,
    #[error("res_packages directory not found")]
    ResPackagesNotFound,
    #[cfg(feature = "json")]
    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),
    #[cfg(feature = "cbor")]
    #[error(transparent)]
    Cbor(#[from] ciborium::ser::Error<std::io::Error>),
    #[error("a pickled {kind} has no {format} form")]
    UnconvertiblePickle { kind: PickleKind, format: ConversionFormat },
}

/// A kind of pickled value that JSON or CBOR conversion cannot represent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickleKind {
    /// An integer outside the 64-bit range.
    BigInteger,
    /// A value kind added to `pickled` after this conversion was written.
    Unknown,
}

impl std::fmt::Display for PickleKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BigInteger => f.write_str("big integer"),
            Self::Unknown => f.write_str("value of an unknown kind"),
        }
    }
}

/// The output format of a pickle conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionFormat {
    Json,
    Cbor,
}

impl std::fmt::Display for ConversionFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json => f.write_str("JSON"),
            Self::Cbor => f.write_str("CBOR"),
        }
    }
}

/// Why the mod folder of a build could not be found.
#[derive(Debug, Error)]
pub enum ModFolderError {
    #[error("{path} could not be read")]
    Read {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path} is not well-formed XML")]
    Parse { path: std::path::PathBuf },
    #[error("{path} lists no search path")]
    NoSearchPath { path: std::path::PathBuf },
}
