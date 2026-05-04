use clap::{Parser, Subcommand};
use std::process::ExitCode;

mod config;
mod error;
mod paths;
mod planner;
mod shell;
mod state;

use crate::config::Config;
use crate::error::{EpError, Result};
use crate::planner::plan_switch;
use crate::state::{SessionState, SessionStateStore};

#[derive(Debug, Parser)]
#[command(name = "ep")]
#[command(about = "Switch named environment-variable profiles")]
struct Cli {
    #[arg(long, global = true, hide = true)]
    emit_shell: bool,

    #[arg(long, hide = true)]
    clear_session_state: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Switch to a profile.
    Switch {
        /// Profile name. If omitted, an interactive picker is opened.
        profile: Option<String>,
    },
    /// Alias for switch.
    S {
        /// Profile name. If omitted, an interactive picker is opened.
        profile: Option<String>,
    },
    /// List configured profiles without printing secret values.
    List,
    /// Print the active profile for this shell session.
    Current,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ep: {err}");
            ExitCode::from(err.exit_code())
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    if cli.clear_session_state {
        let store = SessionStateStore::from_env()?;
        store.clear_current()?;
        return Ok(());
    }

    match cli.command {
        Some(Command::Switch { profile }) | Some(Command::S { profile }) => {
            switch_profile(profile, cli.emit_shell)
        }
        Some(Command::List) => list_profiles(),
        Some(Command::Current) => current_profile(),
        None => {
            eprintln!("Usage: ep <switch|s|list|current> [profile]");
            Ok(())
        }
    }
}

fn switch_profile(profile: Option<String>, emit_shell: bool) -> Result<()> {
    if !emit_shell {
        return Err(EpError::ShellHookRequired);
    }

    let config = Config::load_required()?;
    let store = SessionStateStore::from_env()?;
    store.collect_garbage();

    let target_name = match profile {
        Some(name) => name,
        None => shell::choose_profile(&config.profiles)?,
    };

    let target = config
        .profiles
        .get(&target_name)
        .ok_or_else(|| EpError::ProfileNotFound(target_name.clone()))?;

    let previous = store.load_current()?;
    let plan = plan_switch(previous.as_ref(), target);
    let state = SessionState::new(
        store.session_id().to_owned(),
        store.shell_pid(),
        target_name,
        plan.managed_variable_names(),
    );

    store.save(&state)?;
    print!("{}", shell::emit_plan(&plan));
    Ok(())
}

fn list_profiles() -> Result<()> {
    match Config::load_optional()? {
        Some(config) if !config.profiles.is_empty() => {
            for (name, profile) in config.profiles {
                match profile.description {
                    Some(description) if !description.is_empty() => {
                        println!("{name}\t{description}");
                    }
                    _ => println!("{name}"),
                }
            }
        }
        _ => println!(
            "No profiles configured at {}",
            paths::config_path()?.display()
        ),
    }

    Ok(())
}

fn current_profile() -> Result<()> {
    let store = SessionStateStore::from_env()?;
    store.collect_garbage();

    match store.load_current()? {
        Some(state) => println!("{}", state.active_profile),
        None => println!("No active profile for this shell session"),
    }

    Ok(())
}
