use crate::config::Profile;
use crate::state::SessionState;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPlan {
    pub unset: Vec<String>,
    pub export: BTreeMap<String, String>,
}

impl SwitchPlan {
    pub fn managed_variable_names(&self) -> Vec<String> {
        self.export.keys().cloned().collect()
    }
}

pub fn plan_switch(previous: Option<&SessionState>, target: &Profile) -> SwitchPlan {
    let mut unset = Vec::new();

    if let Some(previous) = previous {
        for name in &previous.managed_variable_names {
            if !target.vars.contains_key(name) {
                unset.push(name.clone());
            }
        }
    }

    unset.sort();
    unset.dedup();

    SwitchPlan {
        unset,
        export: target.vars.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(vars: &[(&str, &str)]) -> Profile {
        Profile {
            description: None,
            vars: vars
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn first_switch_exports_target_variables() {
        let plan = plan_switch(None, &profile(&[("A", "1"), ("B", "2")]));

        assert!(plan.unset.is_empty());
        assert_eq!(plan.export["A"], "1");
        assert_eq!(plan.export["B"], "2");
    }

    #[test]
    fn later_switch_unsets_only_previous_managed_absent_variables() {
        let previous = SessionState {
            session_id: "s1".to_owned(),
            shell_pid: 123,
            active_profile: "old".to_owned(),
            managed_variable_names: vec!["A".to_owned(), "B".to_owned()],
            last_updated_unix_secs: 1,
        };

        let plan = plan_switch(Some(&previous), &profile(&[("B", "new"), ("C", "3")]));

        assert_eq!(plan.unset, vec!["A"]);
        assert_eq!(plan.export["B"], "new");
        assert_eq!(plan.export["C"], "3");
    }
}
