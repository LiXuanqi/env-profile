use crate::error::{EpError, Result};
use std::env;
use std::path::PathBuf;

pub fn config_path() -> Result<PathBuf> {
    if let Ok(path) = env::var("EP_CONFIG_PATH") {
        return Ok(PathBuf::from(path));
    }

    Ok(home_dir()?.join(".config/env-profile/config.toml"))
}

pub fn state_sessions_dir() -> Result<PathBuf> {
    if let Ok(path) = env::var("EP_STATE_DIR") {
        return Ok(PathBuf::from(path));
    }

    Ok(home_dir()?.join(".local/state/env-profile/sessions"))
}

fn home_dir() -> Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| EpError::ConfigInvalid {
            path: PathBuf::from("~"),
            message: "HOME is not set".to_owned(),
        })
}
