use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, EpError>;

#[derive(Debug, thiserror::Error)]
pub enum EpError {
    #[error("config file not found at {0}. Create it with [profiles.<name>] entries.")]
    ConfigMissing(PathBuf),

    #[error("failed to read config at {path}: {source}")]
    ConfigRead {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse config at {path}: {source}")]
    ConfigParse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("invalid config at {path}: {message}")]
    ConfigInvalid { path: PathBuf, message: String },

    #[error("profile not found: {0}")]
    ProfileNotFound(String),

    #[error(
        "switch must be run through the shell hook; add the hook from README.md and run `ep switch` again"
    )]
    ShellHookRequired,

    #[error("EP_SESSION_ID is not set; initialize the shell hook before using this command")]
    MissingSessionId,

    #[error("failed to access session state at {path}: {source}")]
    StateIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse session state at {path}: {source}")]
    StateParse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error(
        "interactive selection requires a controlling terminal; pass a profile name in non-interactive contexts"
    )]
    InteractiveUnavailable,

    #[error("no profile selected; environment unchanged")]
    ProfileSelectionCancelled,

    #[error("profile selection interrupted; environment unchanged")]
    ProfileSelectionInterrupted,
}

impl EpError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::ConfigMissing(_)
            | Self::ConfigRead { .. }
            | Self::ConfigParse { .. }
            | Self::ConfigInvalid { .. }
            | Self::ProfileNotFound(_)
            | Self::ShellHookRequired
            | Self::MissingSessionId
            | Self::StateIo { .. }
            | Self::StateParse { .. }
            | Self::InteractiveUnavailable
            | Self::ProfileSelectionCancelled
            | Self::ProfileSelectionInterrupted => 1,
        }
    }
}
