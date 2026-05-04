# Env Profile Specification

Status: Draft v1

Purpose: Define the intended behavior, boundaries, and operational expectations for a standalone CLI that switches environment-variable profiles for the current interactive shell session on macOS and Linux.

## Normative Language

The key words `MUST`, `MUST NOT`, `REQUIRED`, `SHOULD`, `SHOULD NOT`, `RECOMMENDED`, `MAY`, and `OPTIONAL` are to be interpreted as described in RFC 2119.

## 1. Problem Statement

Engineers often need to switch between sets of environment variables, especially API keys and organization-specific credentials, while working across multiple projects or tenants. Manual shell editing is slow, error-prone, and hard to make repeatable.

This specification defines a local CLI workflow for declaratively storing named environment-variable profiles and applying one profile at a time to the current interactive shell session.

### 1.1 Context

- Current workflow: users manually export and unset variables such as `OPENAI_API_KEY` and `OPENAI_ADMIN_KEY`.
- Primary users: individual engineers working locally on macOS or Linux with `zsh` or `bash`.
- Existing pain or failure mode:
  - switching profiles requires manual shell commands
  - stale variables from a previous context may remain set
  - secrets are easy to expose accidentally when inspecting state

### 1.2 Scope Boundary

Included in this spec:

- a standalone CLI
- a declarative TOML config file stored in the user home directory
- switching profiles in the current `zsh` or `bash` shell session
- interactive and non-interactive profile selection
- per-shell active-profile tracking in local session state
- read-only commands to inspect available profiles, profile variable names, and the current active profile
- profile descriptions to help users choose among similar profiles

Explicitly excluded from this spec:

- cloud sync
- secret manager integration
- encryption at rest
- per-project config layering
- profile inheritance or composition
- references to external environment variables as first-class config values
- shells other than `zsh` and `bash`
- platforms other than macOS and Linux

## 2. Goals and Non-Goals

### 2.1 Goals

- Provide a declarative way to define named profiles containing flat maps of environment variables.
- Allow each profile to include a human-readable description for use in read-only and interactive selection output.
- Allow users to switch profiles in the current shell with a short CLI command such as `ep switch org-a` or `ep s org-a`.
- Ensure variables managed by the previously active profile are unset when absent from the newly activated profile.
- Avoid printing secret values during normal operation.
- Remain compatible with existing shell-based environment setup workflows.

### 2.2 Non-Goals

- Secure secret storage beyond normal file permissions.
- Multi-user sharing or synchronization of profiles.
- Deep configuration features that increase scope for v1, including inheritance, overlays, and project-local overrides.

## 3. System Overview

The system consists of a standalone CLI binary, a user-managed TOML configuration file, a session-scoped local state store, and a small shell hook that enables the CLI to affect the current shell environment.

### 3.1 Main Components

- CLI executable:
  - parses commands
  - loads and validates config
  - resolves the target profile
  - computes environment mutations
  - updates per-shell session state
  - emits shell commands for mutating operations
- TOML config file:
  - stores named profiles and their literal environment-variable values
- Session state store:
  - records active profile state per shell session and enough metadata to support cleanup behavior
- shell hook for `zsh` or `bash`:
  - initializes a shell-session identifier
  - invokes the CLI for mutating commands
  - applies emitted `export` and `unset` commands inside the current shell session
  - clears session state on normal shell exit

### 3.2 Key Flows

1. User runs `ep switch org-a` or `ep s org-a`.
2. The shell hook invokes the CLI in shell-emission mode.
3. The CLI loads config and prior session state for the current shell, computes which variables to `unset` and which to `export`, updates the current shell session state, and writes shell-safe commands to `stdout`.
4. The shell hook evaluates the emitted commands in the current shell.

Interactive variant:

1. User runs `ep switch` with no profile name.
2. The CLI presents an interactive profile picker using the controlling terminal. Rust implementations SHOULD use `inquire::Select` or an equivalent full-screen-style terminal selector rather than a numeric prompt.
3. After selection, the CLI emits only shell-safe mutation commands to `stdout`.
4. The shell hook evaluates the emitted commands in the current shell.

Read-only commands:

1. User runs commands such as `ep list` or `ep current`.
2. The shell hook bypasses shell-evaluation behavior and invokes the CLI directly.
3. The CLI prints normal human-readable output.

### 3.3 External Dependencies

- `zsh` or `bash`:
  - required for shell-hook integration
  - without it, the CLI cannot directly mutate the parent shell environment
- local filesystem:
  - required for config and state persistence
  - failure impact: switching and inspection commands cannot operate correctly
- controlling terminal:
  - required for interactive profile selection
  - failure impact: `ep switch` without a profile name MUST fail in non-interactive contexts unless future flags define an alternative

## 4. Core Domain Model

### 4.1 Entities

- Profile:
  - Purpose: a named config object containing a human-readable description and a flat map of environment variables to literal string values
  - Key fields:
    - `name`
    - `description`
    - `vars` as key/value pairs
  - Invariants:
    - profile names MUST be unique
    - descriptions SHOULD be concise single-line text suitable for terminal display
    - variable names MUST be valid shell environment variable identifiers
    - values are treated as literal strings

- Active Profile State:
  - Purpose: record which profile is currently considered active for one shell session
  - Key fields:
    - active profile name
    - managed variable names from the last successful switch
  - Invariants:
    - the session state MUST reflect only the last successful mutating operation for that shell session
    - tracked variable names MUST be sufficient to unset stale values on the next switch

- Shell Session:
  - Purpose: identify one interactive `zsh` or `bash` process using the tool
  - Key fields:
    - session identifier
    - shell type
    - shell process identifier
    - last updated timestamp
  - Invariants:
    - each interactive shell process MUST have its own session identifier
    - session state for one shell MUST NOT overwrite session state for another shell

### 4.2 State Model

- No active profile:
  - Meaning: no successful switch has been recorded for the current shell session, or session state has been cleared
  - Entry conditions: first run in a shell session, manual session-state deletion, normal shell exit cleanup, or future explicit deactivate command
  - Exit conditions: successful profile switch

- Active profile recorded:
  - Meaning: one named profile is recorded as active for the current shell session
  - Entry conditions: successful `switch`
  - Exit conditions: another successful `switch` replaces it

### 4.3 Session Lifecycle Model

- Session initialization:
  - Meaning: the shell hook creates or refreshes the session identifier for the current interactive shell
  - Entry conditions: shell startup or hook initialization
  - Exit conditions: the shell begins serving `ep` commands

- Session cleanup on normal exit:
  - Meaning: the shell removes its own session state before terminating
  - Entry conditions: shell `EXIT` trap or equivalent cleanup hook fires
  - Exit conditions: session state file is removed

- Session orphaned:
  - Meaning: session state remains on disk after abnormal shell termination
  - Entry conditions: shell crash, forced kill, machine restart, or cleanup hook not executed
  - Exit conditions: later garbage collection removes the orphaned session state

## 5. Interfaces and Contracts

### 5.1 CLI Commands

The CLI MUST support the following v1 commands:

- `ep switch <profile>`
- `ep s <profile>`
- `ep switch`
- `ep s`
- `ep list`
- `ep current`

The CLI MAY expose lower-level internal flags or subcommands to support the shell hook, but v1 user-facing behavior MUST center on the commands above.

### 5.2 Shell Hook Contract

Because a child process cannot directly modify the parent shell environment, v1 MUST rely on a shell hook or function for mutating commands in `zsh` and `bash`.

The shell hook MUST:

- assign a unique session identifier to each interactive shell process
- export that session identifier so CLI invocations can resolve the current shell session
- intercept `switch` and `s`
- invoke the real CLI in a mode that emits shell commands
- evaluate emitted shell commands in the current shell session
- pass through read-only commands without evaluation
- register a shell-exit cleanup hook that clears session state for the current shell session

A representative shape compatible with `zsh` and `bash` is:

```zsh
_ep_init_session() {
  export EP_SESSION_ID="${EP_SESSION_ID:-$$}"
  trap 'command ep --clear-session-state >/dev/null 2>&1 || true' EXIT
}

ep() {
  case "$1" in
    switch|s)
      local script
      script="$(command ep --emit-shell "$@")" || return $?
      eval "$script"
      ;;
    *)
      command ep "$@"
      ;;
  esac
}

_ep_init_session
```

This example is illustrative rather than normative. The implementation MAY vary as long as the behavior contract is preserved.

### 5.3 I/O Contract

In shell-emission mode:

- `stdout` MUST contain only shell-safe commands intended for evaluation
- `stderr` MAY contain user-facing diagnostics
- interactive prompts MUST use the controlling terminal or `stderr` rather than contaminating `stdout`

In read-only mode:

- `stdout` MAY contain normal human-readable output
- secrets MUST NOT be printed

### 5.4 Output Contracts

- `ep list` MUST print available profile names and SHOULD print profile descriptions and variable names when present.
- `ep list` MUST NOT print secret values.
- `ep current` MUST print the active profile name and SHOULD print the managed variable names associated with the active profile.
- `ep current` MUST resolve state for the current shell session rather than a global process-independent active profile.
- If no profile is active, `ep current` SHOULD print a clear empty-state message and return a non-error status.

### 5.5 Error Surface

- Config missing:
  - Trigger: config file not found
  - Expected handling: read-only commands MAY show an empty-state message; `switch` MUST fail with actionable guidance
- Profile not found:
  - Trigger: named profile does not exist
  - Expected handling: command MUST fail without changing state or shell variables
- Invalid config:
  - Trigger: malformed TOML or invalid profile data
  - Expected handling: command MUST fail without changing state or shell variables
- Interactive selection unavailable:
  - Trigger: `ep switch` invoked without a usable terminal
  - Expected handling: command MUST fail with a message indicating that a profile name is required in non-interactive contexts

## 6. Workflows or Execution Model

### 6.1 Happy Path: Non-Interactive Switch

1. User runs `ep switch <profile>`.
2. Shell hook for the current shell invokes the CLI in shell-emission mode.
3. CLI loads config from the configured home-directory path.
4. CLI loads prior session state for the current shell if present.
5. CLI computes:
   - variables to unset from the previous profile but absent from the new profile
   - variables to export from the new profile
6. CLI persists the new active-profile state for the current shell session.
7. CLI emits `unset` and `export` commands to `stdout`.
8. Shell hook evaluates the emitted commands in the current shell.

### 6.2 Happy Path: Interactive Switch

1. User runs `ep switch`.
2. Shell hook for the current shell invokes the CLI in shell-emission mode.
3. CLI discovers available profiles and opens an interactive chooser on the controlling terminal. Rust implementations SHOULD use `inquire::Select` for this chooser.
4. The chooser SHOULD display profile names together with descriptions when present.
5. User selects one profile.
6. CLI performs the same mutation planning and state update as the non-interactive switch flow.
7. Shell hook evaluates the emitted commands in the current shell.

### 6.3 Read-Only Commands

- `ep list`:
  - loads config
  - prints profile names
  - SHOULD print descriptions when present
  - SHOULD print variable names when present
  - does not consult shell-emission mode
- `ep current`:
  - loads session state for the current shell
  - prints the active profile name
  - SHOULD print managed variable names
  - does not print variable values in v1

### 6.4 Switching Semantics

When activating profile `B` after profile `A`:

- every variable tracked as managed by `A` and absent from `B` MUST be unset
- every variable present in `B` MUST be exported with the value defined in `B`
- variables not managed by the previously active profile MUST remain untouched

### 6.5 Multi-Shell State and Cleanup

v1 MUST treat active profile state as session-scoped rather than global.

Requirements:

- two concurrently open shells MAY have different active profiles at the same time
- switching a profile in shell `S1` MUST NOT update or overwrite the recorded active profile for shell `S2`
- `ep current` in shell `S1` MUST report only the active profile associated with `S1`
- session state MUST be keyed by a shell-session identifier rather than a single global active-profile file

Normal cleanup:

- the shell hook MUST register an exit handler that clears the session state for that shell on normal shell termination

Abnormal termination and stale state:

- because shells may terminate without running exit hooks, the CLI MUST tolerate orphaned session-state records
- each session-state record MUST include enough metadata to support stale-state detection, including at least a session identifier, shell process identifier, and last updated timestamp
- the CLI SHOULD perform opportunistic garbage collection of stale session-state records during mutating commands and MAY do so during read-only commands
- stale session-state cleanup MUST NOT modify unrelated live shell sessions

## 7. Configuration and Policy

### 7.1 Config Location

The v1 config source MUST be a single TOML file in the user home directory:

`~/.config/env-profile/config.toml`

Assumption:

- The earlier shorthand path `~/.config/env-profile` is interpreted as a config directory rather than a file path. The concrete config file path for v1 is `~/.config/env-profile/config.toml`.

### 7.2 Config Format

Profiles MUST be defined as a flat map of environment variables under a TOML structure equivalent to:

```toml
[profiles.org_a]
description = "Org A development credentials"
vars.OPENAI_API_KEY = "sk-org-a"
vars.OPENAI_ADMIN_KEY = "adm-org-a"

[profiles.org_b]
description = "Org B production credentials"
vars.OPENAI_API_KEY = "sk-org-b"
vars.OPENAI_ADMIN_KEY = "adm-org-b"
```

An equivalent explicit nested form is also valid:

```toml
[profiles.org_a]
description = "Org A development credentials"

[profiles.org_a.vars]
OPENAI_API_KEY = "sk-org-a"
OPENAI_ADMIN_KEY = "adm-org-a"

[profiles.org_b]
description = "Org B production credentials"

[profiles.org_b.vars]
OPENAI_API_KEY = "sk-org-b"
OPENAI_ADMIN_KEY = "adm-org-b"
```

Config rules:

- top-level profile keys MUST be unique
- each profile MAY include a `description` string
- profile values MUST be string literals in v1
- environment variables MUST be stored under a dedicated `vars` table
- nested inheritance or composition MUST NOT be supported in v1

### 7.3 State Location

Session state MUST be stored under:

`~/.local/state/env-profile/sessions/`

The exact file layout is implementation-defined, but each session-state record MUST capture:

- session identifier
- shell process identifier
- active profile name
- managed variable names from the active profile
- last updated timestamp

### 7.4 Compatibility Policy

The tool MUST remain compatible with existing shell-based environment setup tools by:

- limiting mutation to variables managed by the active profile mechanism
- leaving unrelated environment variables untouched
- avoiding global shell side effects beyond the evaluated export/unset commands

## 8. Failure Handling and Recovery

- Config parse or validation failure:
  - Detection: CLI load step fails
  - Automatic response: abort command before writing new state or emitting mutation output
  - Operator action: fix config file contents

- Session state missing or corrupt:
  - Detection: session-state load step fails
  - Automatic response: treat the current shell as having no active profile when safe, or fail if the corruption prevents correct cleanup semantics
  - Operator action: remove or repair the affected session-state record

- Stale orphaned session state:
  - Detection: recorded shell metadata no longer corresponds to a live shell session
  - Automatic response: remove the orphaned session-state record when safe
  - Operator action: manual cleanup remains allowed if automatic cleanup is insufficient

- Partial shell application failure:
  - Detection: shell evaluation returns non-zero or aborts
  - Automatic response: unspecified in v1 beyond surfacing the failure
  - Operator action: re-run the command or inspect emitted script in a future debug mode

## 9. Observability

v1 observability expectations are minimal.

- Logs:
  - user-facing diagnostics MAY be written to `stderr`
- Metrics:
  - not required
- Traces:
  - not required
- User-visible status:
  - `ep current` is the primary status surface
- Debugging hooks:
  - a future verbose or debug mode MAY be added, but MUST avoid printing secrets

## 10. Security and Trust Boundaries

- Sensitive data handled:
  - literal secret values stored in config and exported to the shell environment
- Permission model:
  - security relies on local filesystem permissions and user account isolation
- Isolation boundary:
  - this tool is single-user, local-only, and scoped to the current shell session
- External execution or side effects:
  - shell hook evaluation is a trust boundary and MUST evaluate only CLI-emitted shell commands
- Audit expectations:
  - v1 does not require audit logging

Security requirements:

- The CLI MUST NOT print secret values during normal operations such as `list` and `current`.
- Interactive selection and diagnostics SHOULD avoid revealing secret values.
- Documentation SHOULD instruct users to protect config and state files with appropriate filesystem permissions.
- Documentation SHOULD explain that active profile tracking is per shell session rather than globally shared across all terminals.

## 11. Testing and Validation

- Unit tests:
  - config parsing and validation
  - switch planning logic for `unset` and `export`
  - state-file read/write behavior
  - command routing for `switch`, `list`, and `current`
- Integration tests:
  - shell-emission output for representative profile switches
  - interactive selection flow under a pseudo-terminal
- End-to-end or smoke checks:
  - switch from profile `A` to profile `B` and verify stale variables are removed
  - verify `ep list` does not print secret values
- verify `ep current` prints the active profile name and managed variable names without printing secret values
- Acceptance criteria:
  - a user can define multiple profiles in TOML and switch between them in the current `zsh` or `bash` shell without manually writing `export` commands

## 12. Open Questions or Deferred Decisions

- Support literal values plus references to existing environment variables.
  - Why unresolved: useful, but not required for MVP
- Add profile inheritance, composition, or layered global plus project-local config.
  - Why unresolved: explicitly out of scope for v1
- Add richer read-only inspection such as value redaction controls or verbose state metadata.
  - Why unresolved: variable-name display is included in v1, but deeper inspection is not required for the initial workflow
- Add a dedicated deactivate command.
  - Why unresolved: not requested for MVP, though the state model can accommodate it

## 13. Rust Implementation Guidance

This section is non-normative. It records recommended Rust libraries for an implementation that satisfies the behavior defined above.

Recommended runtime dependencies:

- `clap` with the `derive` feature:
  - command parsing for `switch`, `s`, `list`, `current`, and internal support flags such as `--emit-shell`
- `serde` with the `derive` feature:
  - typed serialization and deserialization for config and session-state data
- `toml`:
  - parsing `~/.config/env-profile/config.toml`
- `serde_json`:
  - storing machine-owned session-state records under `~/.local/state/env-profile/sessions/`
- `thiserror`:
  - typed domain errors for config validation, profile lookup, shell emission, and state handling
- `anyhow`:
  - ergonomic error propagation at the CLI boundary
- `fs-err`:
  - filesystem operations with path-aware error messages
- `shell-escape`:
  - shell-safe escaping for emitted `export` commands
- `inquire`:
  - interactive profile selection with `Select`, matching the terminal picker style used by `xgit branch`
- `rustix` with the `process` feature:
  - process checks for opportunistic stale-session cleanup

Recommended development dependencies:

- `assert_cmd`:
  - command-level CLI tests
- `tempfile`:
  - isolated config and state directories in tests
- `insta`:
  - snapshot tests for shell-emission output and read-only command formatting
- `portable-pty`:
  - pseudo-terminal integration tests for interactive selection and shell-hook behavior

Implementation note:

- Avoid relying on platform-convention directory helpers such as `directories::ProjectDirs` for the required config and state paths. This specification explicitly requires Unix-style paths under the user home directory on both macOS and Linux:
  - `~/.config/env-profile/config.toml`
  - `~/.local/state/env-profile/sessions/`
