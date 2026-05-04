# Env Profile

`ep` switches named environment-variable profiles for the current interactive
`zsh` or `bash` session.

## Installation

Install from crates.io:

```sh
cargo install env-profile
```

This installs the `ep` binary into Cargo's bin directory, usually
`~/.cargo/bin`. Make sure that directory is on your `PATH`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Verify the binary is available:

```sh
ep --help
```

After installation, add the shell hook below to `.zshrc` or `.bashrc` so
`ep switch` and `ep s` can update the current shell environment.

## Config

Create `~/.config/env-profile/config.toml`:

```toml
[profiles.org_a]
description = "Org A development credentials"
vars.OPENAI_API_KEY = "sk-org-a"
vars.OPENAI_ADMIN_KEY = "adm-org-a"

[profiles.org_b]
description = "Org B production credentials"

[profiles.org_b.vars]
OPENAI_API_KEY = "sk-org-b"
OPENAI_ADMIN_KEY = "adm-org-b"
```

Protect this file with normal local filesystem permissions because values are
stored as literal strings.

## Shell Hook

Add this to `.zshrc` or `.bashrc` after installing the `ep` binary:

```sh
_ep_init_session() {
  export EP_SESSION_ID="$$"
  export EP_SHELL_PID="$$"
  export EP_SHELL="${SHELL##*/}"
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

## Commands

- `ep list` prints profile names, descriptions, and managed variable names, never values.
- `ep current` prints the active profile and managed variable names for this shell session.
- `ep switch org_a` or `ep s org_a` activates a profile.
- `ep switch` or `ep s` opens a terminal picker.

Session state is stored per shell under
`~/.local/state/env-profile/sessions/`, so different terminals can keep
different active profiles.
