use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("env-profile-cli-{name}-{suffix}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_config(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("config.toml");
    fs::write(
        &path,
        r#"
        [profiles.org_a]
        description = "Org A development"
        vars.OPENAI_API_KEY = "sk-org-a"
        vars.ONLY_A = "a"

        [profiles.org_b]
        description = "Org B production"
        vars.OPENAI_API_KEY = "sk-org-b"
        vars.OPENAI_ADMIN_KEY = "adm-org-b"
        "#,
    )
    .unwrap();
    path
}

fn ep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ep"))
}

#[test]
fn list_prints_names_and_descriptions_without_values() {
    let dir = temp_dir("list");
    let config = write_config(&dir);

    let output = ep()
        .arg("list")
        .env("EP_CONFIG_PATH", config)
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("org_a"));
    assert!(stdout.contains("Org A development"));
    assert!(stdout.contains("OPENAI_API_KEY"));
    assert!(stdout.contains("ONLY_A"));
    assert!(!stdout.contains("sk-org-a"));
    assert!(!stdout.contains("adm-org-b"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn emit_shell_switch_exports_profile_and_current_reads_session_state() {
    let dir = temp_dir("switch");
    let config = write_config(&dir);
    let state = dir.join("sessions");

    let switch = ep()
        .args(["--emit-shell", "switch", "org_a"])
        .env("EP_CONFIG_PATH", &config)
        .env("EP_STATE_DIR", &state)
        .env("EP_SESSION_ID", "session-1")
        .env("EP_SHELL_PID", std::process::id().to_string())
        .output()
        .unwrap();

    assert!(switch.status.success());
    let stdout = String::from_utf8(switch.stdout).unwrap();
    assert!(stdout.contains("export OPENAI_API_KEY='sk-org-a'"));
    assert!(stdout.contains("export ONLY_A='a'"));

    let current = ep()
        .arg("current")
        .env("EP_STATE_DIR", &state)
        .env("EP_SESSION_ID", "session-1")
        .env("EP_SHELL_PID", std::process::id().to_string())
        .output()
        .unwrap();

    assert!(current.status.success());
    let stdout = String::from_utf8(current.stdout).unwrap();
    assert!(stdout.contains("active profile: org_a"));
    assert!(stdout.contains("vars: ONLY_A, OPENAI_API_KEY"));
    assert!(!stdout.contains("sk-org-a"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn emit_shell_s_alias_routes_to_switch() {
    let dir = temp_dir("alias");
    let config = write_config(&dir);
    let state = dir.join("sessions");

    let output = ep()
        .args(["--emit-shell", "s", "org_a"])
        .env("EP_CONFIG_PATH", &config)
        .env("EP_STATE_DIR", &state)
        .env("EP_SESSION_ID", "session-1")
        .env("EP_SHELL_PID", std::process::id().to_string())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("export OPENAI_API_KEY='sk-org-a'"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn switching_profiles_unsets_previous_managed_variables_missing_from_target() {
    let dir = temp_dir("stale");
    let config = write_config(&dir);
    let state = dir.join("sessions");

    let first = ep()
        .args(["--emit-shell", "switch", "org_a"])
        .env("EP_CONFIG_PATH", &config)
        .env("EP_STATE_DIR", &state)
        .env("EP_SESSION_ID", "session-1")
        .env("EP_SHELL_PID", std::process::id().to_string())
        .output()
        .unwrap();
    assert!(first.status.success());

    let second = ep()
        .args(["--emit-shell", "switch", "org_b"])
        .env("EP_CONFIG_PATH", &config)
        .env("EP_STATE_DIR", &state)
        .env("EP_SESSION_ID", "session-1")
        .env("EP_SHELL_PID", std::process::id().to_string())
        .output()
        .unwrap();

    assert!(second.status.success());
    let stdout = String::from_utf8(second.stdout).unwrap();
    assert!(stdout.contains("unset ONLY_A"));
    assert!(stdout.contains("export OPENAI_API_KEY='sk-org-b'"));
    assert!(stdout.contains("export OPENAI_ADMIN_KEY='adm-org-b'"));

    let _ = fs::remove_dir_all(dir);
}
