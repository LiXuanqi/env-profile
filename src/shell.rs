use crate::config::Profile;
use crate::error::{EpError, Result};
use crate::planner::SwitchPlan;
use inquire::{InquireError, Select};
use std::collections::BTreeMap;

pub fn emit_plan(plan: &SwitchPlan) -> String {
    let mut script = String::new();

    for name in &plan.unset {
        script.push_str("unset ");
        script.push_str(name);
        script.push('\n');
    }

    for (name, value) in &plan.export {
        script.push_str("export ");
        script.push_str(name);
        script.push('=');
        script.push_str(&quote_shell_string(value));
        script.push('\n');
    }

    script
}

pub fn choose_profile(profiles: &BTreeMap<String, Profile>) -> Result<String> {
    if profiles.is_empty() {
        return Err(EpError::ProfileNotFound("<none configured>".to_owned()));
    }

    let options = profile_options(profiles);
    let selected = Select::new("Select profile:", options)
        .prompt()
        .map_err(map_inquire_error)?;

    Ok(selected.name)
}

fn map_inquire_error(error: InquireError) -> EpError {
    match error {
        InquireError::OperationCanceled => EpError::ProfileSelectionCancelled,
        InquireError::OperationInterrupted => EpError::ProfileSelectionInterrupted,
        _ => EpError::InteractiveUnavailable,
    }
}

#[derive(Debug, Clone)]
struct ProfileOption {
    name: String,
    label: String,
}

impl std::fmt::Display for ProfileOption {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.label)
    }
}

fn profile_options(profiles: &BTreeMap<String, Profile>) -> Vec<ProfileOption> {
    profiles
        .iter()
        .map(|(name, profile)| {
            let label = match profile.description.as_deref() {
                Some(description) if !description.is_empty() => {
                    format!("{name} - {description}")
                }
                _ => name.clone(),
            };

            ProfileOption {
                name: name.clone(),
                label,
            }
        })
        .collect()
}

fn quote_shell_string(value: &str) -> String {
    if value.is_empty() {
        return "''".to_owned();
    }

    let mut quoted = String::from("'");
    for ch in value.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_unsets_before_exports() {
        let mut export = BTreeMap::new();
        export.insert("A".to_owned(), "1".to_owned());
        export.insert("B".to_owned(), "two words".to_owned());
        let plan = SwitchPlan {
            unset: vec!["OLD".to_owned()],
            export,
        };

        assert_eq!(
            emit_plan(&plan),
            "unset OLD\nexport A='1'\nexport B='two words'\n"
        );
    }

    #[test]
    fn quotes_literal_shell_values() {
        let mut export = BTreeMap::new();
        export.insert("EMPTY".to_owned(), "".to_owned());
        export.insert("QUOTE".to_owned(), "a'b".to_owned());
        export.insert("DOLLAR".to_owned(), "$HOME `date`".to_owned());
        let plan = SwitchPlan {
            unset: Vec::new(),
            export,
        };

        assert_eq!(
            emit_plan(&plan),
            "export DOLLAR='$HOME `date`'\nexport EMPTY=''\nexport QUOTE='a'\\''b'\n"
        );
    }

    #[test]
    fn profile_options_include_descriptions_without_losing_names() {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "org_a".to_owned(),
            Profile {
                description: Some("Org A dev".to_owned()),
                vars: BTreeMap::new(),
            },
        );
        profiles.insert(
            "org_b".to_owned(),
            Profile {
                description: None,
                vars: BTreeMap::new(),
            },
        );

        let options = profile_options(&profiles);

        assert_eq!(options[0].name, "org_a");
        assert_eq!(options[0].to_string(), "org_a - Org A dev");
        assert_eq!(options[1].name, "org_b");
        assert_eq!(options[1].to_string(), "org_b");
    }

    #[test]
    fn maps_picker_cancel_to_friendly_error() {
        let err = map_inquire_error(InquireError::OperationCanceled);

        assert_eq!(
            err.to_string(),
            "no profile selected; environment unchanged"
        );
    }

    #[test]
    fn maps_picker_interrupt_to_friendly_error() {
        let err = map_inquire_error(InquireError::OperationInterrupted);

        assert_eq!(
            err.to_string(),
            "profile selection interrupted; environment unchanged"
        );
    }
}
