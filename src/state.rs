use crate::error::{EpError, Result};
use crate::paths;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    pub session_id: String,
    pub shell_pid: u32,
    pub active_profile: String,
    pub managed_variable_names: Vec<String>,
    pub last_updated_unix_secs: u64,
}

impl SessionState {
    pub fn new(
        session_id: String,
        shell_pid: u32,
        active_profile: String,
        mut managed_variable_names: Vec<String>,
    ) -> Self {
        managed_variable_names.sort();
        managed_variable_names.dedup();

        Self {
            session_id,
            shell_pid,
            active_profile,
            managed_variable_names,
            last_updated_unix_secs: now_unix_secs(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionStateStore {
    sessions_dir: PathBuf,
    session_id: String,
    shell_pid: u32,
}

impl SessionStateStore {
    pub fn from_env() -> Result<Self> {
        let session_id = env::var("EP_SESSION_ID").map_err(|_| EpError::MissingSessionId)?;
        let shell_pid = env::var("EP_SHELL_PID")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or_else(std::process::id);

        Self::new(paths::state_sessions_dir()?, session_id, shell_pid)
    }

    pub fn new(sessions_dir: PathBuf, session_id: String, shell_pid: u32) -> Result<Self> {
        if session_id.trim().is_empty() {
            return Err(EpError::MissingSessionId);
        }

        Ok(Self {
            sessions_dir,
            session_id,
            shell_pid,
        })
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn shell_pid(&self) -> u32 {
        self.shell_pid
    }

    pub fn load_current(&self) -> Result<Option<SessionState>> {
        self.load(&self.state_path())
    }

    pub fn save(&self, state: &SessionState) -> Result<()> {
        fs::create_dir_all(&self.sessions_dir).map_err(|source| EpError::StateIo {
            path: self.sessions_dir.clone(),
            source,
        })?;

        let path = self.state_path();
        let data = serde_json::to_vec_pretty(state).expect("session state should serialize");
        fs::write(&path, data).map_err(|source| EpError::StateIo { path, source })
    }

    pub fn clear_current(&self) -> Result<()> {
        let path = self.state_path();
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(EpError::StateIo { path, source }),
        }
    }

    pub fn collect_garbage(&self) {
        let Ok(entries) = fs::read_dir(&self.sessions_dir) else {
            return;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            if path == self.state_path() {
                continue;
            }

            if let Ok(Some(state)) = self.load(&path)
                && !process_is_alive(state.shell_pid)
            {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn load(&self, path: &Path) -> Result<Option<SessionState>> {
        match fs::read_to_string(path) {
            Ok(contents) => {
                let state: SessionState =
                    serde_json::from_str(&contents).map_err(|source| EpError::StateParse {
                        path: path.to_owned(),
                        source,
                    })?;
                Ok(Some(state))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(EpError::StateIo {
                path: path.to_owned(),
                source,
            }),
        }
    }

    fn state_path(&self) -> PathBuf {
        self.sessions_dir
            .join(format!("{}.json", sanitize_session_id(&self.session_id)))
    }
}

fn sanitize_session_id(session_id: &str) -> String {
    session_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(target_os = "linux")]
fn process_is_alive(pid: u32) -> bool {
    PathBuf::from(format!("/proc/{pid}")).exists()
}

#[cfg(not(target_os = "linux"))]
fn process_is_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "env-profile-test-{name}-{}-{}",
            std::process::id(),
            now_unix_secs()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_loads_and_clears_current_session_state() {
        let dir = temp_dir("state-roundtrip");
        let store = SessionStateStore::new(dir.clone(), "session/a".to_owned(), 123).unwrap();
        let state = SessionState::new(
            "session/a".to_owned(),
            123,
            "org_a".to_owned(),
            vec!["B".to_owned(), "A".to_owned(), "A".to_owned()],
        );

        store.save(&state).unwrap();
        let loaded = store.load_current().unwrap().unwrap();

        assert_eq!(loaded.active_profile, "org_a");
        assert_eq!(loaded.managed_variable_names, vec!["A", "B"]);

        store.clear_current().unwrap();
        assert!(store.load_current().unwrap().is_none());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn isolates_sessions_by_id() {
        let dir = temp_dir("state-isolation");
        let one = SessionStateStore::new(dir.clone(), "one".to_owned(), 1).unwrap();
        let two = SessionStateStore::new(dir.clone(), "two".to_owned(), 2).unwrap();

        one.save(&SessionState::new(
            "one".to_owned(),
            1,
            "org_a".to_owned(),
            vec!["A".to_owned()],
        ))
        .unwrap();

        assert!(two.load_current().unwrap().is_none());

        let _ = fs::remove_dir_all(dir);
    }
}
