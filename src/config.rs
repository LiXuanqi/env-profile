use crate::error::{EpError, Result};
use crate::paths;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Config {
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub description: Option<String>,
    pub vars: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default)]
    profiles: BTreeMap<String, RawProfile>,
}

#[derive(Debug, Deserialize)]
struct RawProfile {
    description: Option<String>,
    vars: Option<BTreeMap<String, String>>,
}

impl Config {
    pub fn load_required() -> Result<Self> {
        let path = paths::config_path()?;
        if !path.exists() {
            return Err(EpError::ConfigMissing(path));
        }

        Self::load_from_path(&path)
    }

    pub fn load_optional() -> Result<Option<Self>> {
        let path = paths::config_path()?;
        if !path.exists() {
            return Ok(None);
        }

        Self::load_from_path(&path).map(Some)
    }

    fn load_from_path(path: &Path) -> Result<Self> {
        let contents = fs::read_to_string(path).map_err(|source| EpError::ConfigRead {
            path: path.to_owned(),
            source,
        })?;

        let raw: RawConfig = toml::from_str(&contents).map_err(|source| EpError::ConfigParse {
            path: path.to_owned(),
            source,
        })?;

        Self::from_raw(path, raw)
    }

    fn from_raw(path: &Path, raw: RawConfig) -> Result<Self> {
        let mut profiles = BTreeMap::new();

        for (name, raw_profile) in raw.profiles {
            if name.trim().is_empty() {
                return invalid(path, "profile names must not be empty");
            }

            let vars = raw_profile.vars.ok_or_else(|| EpError::ConfigInvalid {
                path: path.to_owned(),
                message: format!("profile `{name}` must define a vars table"),
            })?;

            for variable in vars.keys() {
                if !is_valid_env_name(variable) {
                    return invalid(
                        path,
                        format!(
                            "profile `{name}` contains invalid environment variable `{variable}`"
                        ),
                    );
                }
            }

            profiles.insert(
                name,
                Profile {
                    description: raw_profile.description,
                    vars,
                },
            );
        }

        Ok(Self { profiles })
    }
}

pub fn is_valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        Some(first) if first == '_' || first.is_ascii_alphabetic() => {}
        _ => return false,
    }

    chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}

fn invalid<T>(path: &Path, message: impl Into<String>) -> Result<T> {
    Err(EpError::ConfigInvalid {
        path: path.to_owned(),
        message: message.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &str) -> Result<Config> {
        let raw: RawConfig = toml::from_str(input).unwrap();
        Config::from_raw(Path::new("/tmp/config.toml"), raw)
    }

    #[test]
    fn parses_supported_profile_shapes() {
        let config = parse(
            r#"
            [profiles.org_a]
            description = "Org A"
            vars.OPENAI_API_KEY = "sk-a"

            [profiles.org_b]
            description = "Org B"

            [profiles.org_b.vars]
            OPENAI_API_KEY = "sk-b"
            OPENAI_ADMIN_KEY = "adm-b"
            "#,
        )
        .unwrap();

        assert_eq!(
            config.profiles["org_a"].description.as_deref(),
            Some("Org A")
        );
        assert_eq!(config.profiles["org_a"].vars["OPENAI_API_KEY"], "sk-a");
        assert_eq!(config.profiles["org_b"].vars.len(), 2);
    }

    #[test]
    fn rejects_missing_vars_table() {
        let err = parse(
            r#"
            [profiles.org_a]
            description = "Org A"
            "#,
        )
        .unwrap_err();

        assert!(err.to_string().contains("must define a vars table"));
    }

    #[test]
    fn validates_environment_variable_names() {
        assert!(is_valid_env_name("OPENAI_API_KEY"));
        assert!(is_valid_env_name("_TOKEN"));
        assert!(!is_valid_env_name("1TOKEN"));
        assert!(!is_valid_env_name("BAD-NAME"));
        assert!(!is_valid_env_name(""));
    }
}
