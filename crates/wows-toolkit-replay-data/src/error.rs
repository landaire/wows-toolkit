//! Errors of the replay and game-data loads.

/// Reasons a replay could not become a [`ReplayReportModel`](crate::model::ReplayReportModel).
#[derive(Debug, Clone, thiserror::Error)]
pub enum ReplayLoadError {
    /// Reading the replay file off disk failed (not found, permissions, truncated).
    #[error("failed to read replay file: {0}")]
    Io(String),
    /// The replay's `clientVersionFromExe` did not parse into a build number.
    #[error("could not parse the replay's client version")]
    VersionParse,
    /// The replay's build is neither installed nor in the game data cache.
    #[error("replay build {build} is not installed (no bin/{build} directory found)")]
    UnsupportedVersion {
        build: u32,
        /// The `major.minor.patch` the replay names, which a download can match on another
        /// server's build. `None` when the caller did not give it.
        version: Option<String>,
    },
    /// The game VFS, `GameParams`, or entity scripts could not be loaded.
    #[error("failed to load game data: {0}")]
    GameData(String),
    /// The replay's header/metadata block itself was corrupt or malformed.
    #[error("failed to parse replay: {0}")]
    Parse(String),
    /// The parse stopped on a fault in the reader rather than in the file.
    #[error("failed to parse replay: the reader stopped on an internal error: {report}")]
    Panicked { report: wows_toolkit_services::supervision::PanicReport },
    /// The replay loader's thread stopped while it was reading this replay, or gave up before
    /// reading it.
    #[error("the replay loader stopped while reading {}: {stop}", path.display())]
    LoaderStopped { path: std::path::PathBuf, stop: wows_toolkit_services::supervision::WorkerStop },
    /// The replay loader is not running, so the replay was not read.
    #[error("the replay loader is not running, so {} was not read", path.display())]
    LoaderGone { path: std::path::PathBuf },
    /// Too little memory was available to load the replay's game data, after cached data was
    /// released.
    #[error("not enough memory to load the game data: {needed} is needed and {available} is available")]
    NotEnoughMemory {
        needed: wows_toolkit_services::memory::ByteCount,
        available: wows_toolkit_services::memory::ByteCount,
    },
    /// Another recording was offered as this battle and is not it.
    #[error("{0}")]
    AltRefused(#[from] AltRefusal),
}

impl ReplayLoadError {
    /// Whether the file itself is what failed: one the game may still be writing, or one that
    /// will not read until it changes.
    ///
    /// Missing or broken game data is this machine's state, not the file's, and a reader fault
    /// is this build's.
    pub fn is_unreadable_file(&self) -> bool {
        match self {
            Self::Io(_) | Self::VersionParse | Self::Parse(_) => true,
            Self::UnsupportedVersion { .. }
            | Self::GameData(_)
            | Self::Panicked { .. }
            | Self::LoaderStopped { .. }
            | Self::LoaderGone { .. }
            | Self::NotEnoughMemory { .. }
            | Self::AltRefused(_) => false,
        }
    }
}

/// Why another recording was refused.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum AltRefusal {
    #[error("it was recorded on {alt} and this battle on {primary}")]
    Version { primary: String, alt: String },
    #[error("the battle it belongs to could not be read from it")]
    NoArenaId,
    #[error("it is a recording of battle {alt}, not {primary}")]
    OtherBattle { primary: wows_replays::types::ArenaId, alt: wows_replays::types::ArenaId },
}
