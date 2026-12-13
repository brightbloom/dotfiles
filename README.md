# dotfiles

[chezmoi](https://www.chezmoi.io) manages shell, editor, terminal, git, and Claude Code configuration for all machines. Anything that names the employer (ADI) or depends on the corporate network lives in a second repo (`chezmoi-adi`) that only the work machine applies.

## Explanation

### Two chezmoi instances

chezmoi supports one source directory per instance, so the split is two instances with separate source directories and config files. Both config files sit in `~/.config/chezmoi`, so the instances share one state database (`chezmoistate.boltdb`) and can't run at the same time. `cz-apply` runs them one after the other.

- **Generic** - source `~/.local/share/chezmoi`, config `~/.config/chezmoi/chezmoi.toml`. Applied on all machines.
- **ADI** - source `~/.local/share/chezmoi-adi`, config `~/.config/chezmoi/adi.toml`. Applied on the work machine only. See `~/.local/share/chezmoi-adi/README.md`.

The two instances write different targets, except `~/.claude/settings.json` (below). Generic configs read ADI-only values through include lines that have no effect when the ADI file is missing.

- **git** - `~/.config/git/config` ends with `[include] path = ~/.config/git/config.adi`. It is last so values in the included file override the ones above it.
- **zsh** - `~/.zshrc` sources `~/.config/zsh/adi.zsh` if the file exists.
- **Claude Code** - `settings.json` has no include mechanism. This repo writes the file without internal plugin marketplaces, and the ADI instance merges them in with a `modify_` script (chezmoi pipes the existing file through it). A generic apply removes them again, so on the work machine the generic instance applies first and the ADI instance second (`cz-apply`).

### Per-machine data

chezmoi prompts once for `work` (true on the work machine), `name`, and `email` when it first renders `.chezmoi.toml.tmpl`. The answers go in that machine's `~/.config/chezmoi/chezmoi.toml` and never in the repo. Templates read them as `.work`, `.name`, and `.email`. chezmoi renders with `missingkey=error`, so `chezmoi apply` exits with an error naming any unset key that a template references.

### Regular files for shell and Claude Code config

chezmoi writes `~/.zshrc`, `~/.zshenv`, and everything under `~/.claude` as regular files. The previous setup symlinked them into `~/.config`. Symlinks there conflict with chezmoi managing the same paths.

### Scripts and externals

- `run_onchange_after_install-packages.sh.tmpl` - runs `brew bundle --no-upgrade` when the hash of `~/.config/homebrew/Brewfile` changes.
- `run_onchange_after_build-plants.sh.tmpl` - runs `cargo build --release` for the splash-screen program in `~/.config/plants` when `Cargo.lock` or `src/*.rs` change. It needs a Rust toolchain.
- `.chezmoiexternal.toml` - extracts the nvm v0.40.4 release archive into `~/.config/nvm`. The URL pins the version, so upgrades happen when the URL changes. chezmoi leaves installed Node versions under `nvm/versions` unmanaged.

### Not managed

- **`gh/hosts.yml`** - lists logged-in accounts and differs per machine. `gh auth login` recreates it.
- **`github-copilot/`** - authentication state.
- **`~/.claude/skills/synced`** - runtime state.

## How-to guides

### Set up a personal machine

1. Install chezmoi and `gh`, then sign in to the personal GitHub account.

   ```sh
   brew install chezmoi gh
   gh auth login
   ```

2. Clone and apply. At the prompts, answer `work = false` and enter your name and email.

   ```sh
   chezmoi init --apply <generic-repo-url>
   ```

### Set up the work machine

1. Run both steps above, answering `work = true` and entering the work name and email.
2. Follow "Set up the work machine" in `~/.local/share/chezmoi-adi/README.md`.

### Change a managed file

1. Edit the source copy, check the diff, and apply.

   ```sh
   chezmoi edit ~/.zshrc
   chezmoi diff
   chezmoi apply
   ```

2. If an application (Zed, Claude Code) rewrote the file in your home directory, copy it back with `chezmoi re-add <path>`.

**Do not `re-add` `~/.claude/settings.json` on the work machine**, because it copies the ADI marketplaces into this repo. Use `chezmoi edit ~/.claude/settings.json` instead.

### Add a file

```sh
chezmoi add ~/.config/<tool>/<file>
```

For a value that differs per machine, add it as a template and branch on `.work`.

```sh
chezmoi add --template ~/.config/<tool>/<file>
```

### Add a package

```sh
chezmoi edit ~/.config/homebrew/Brewfile
chezmoi apply
```

### Upgrade nvm

Change the version in the URL in `.chezmoiexternal.toml`, then run `chezmoi apply`.

### Commit and push

```sh
chezmoi cd
```

In Lazygit, stage and commit. Push with `P` while the personal `gh` account is active (`gh auth switch` changes it).
