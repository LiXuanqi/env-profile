use crate::config::Profile;
use crate::error::{EpError, Result};
use crate::planner::SwitchPlan;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};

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

    let tty = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|_| EpError::InteractiveUnavailable)?;
    let mut reader = BufReader::new(
        tty.try_clone()
            .map_err(|_| EpError::InteractiveUnavailable)?,
    );
    let mut writer = tty;

    writeln!(writer, "Select profile:").map_err(|_| EpError::InteractiveUnavailable)?;
    for (index, (name, profile)) in profiles.iter().enumerate() {
        match profile.description.as_deref() {
            Some(description) if !description.is_empty() => {
                writeln!(writer, "{}. {} - {}", index + 1, name, description)
            }
            _ => writeln!(writer, "{}. {}", index + 1, name),
        }
        .map_err(|_| EpError::InteractiveUnavailable)?;
    }
    write!(writer, "> ").map_err(|_| EpError::InteractiveUnavailable)?;
    writer
        .flush()
        .map_err(|_| EpError::InteractiveUnavailable)?;

    let mut input = String::new();
    reader
        .read_line(&mut input)
        .map_err(|_| EpError::InteractiveUnavailable)?;

    let selection = input
        .trim()
        .parse::<usize>()
        .map_err(|_| EpError::InvalidSelection)?;

    profiles
        .keys()
        .nth(selection.saturating_sub(1))
        .cloned()
        .ok_or(EpError::InvalidSelection)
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
}
