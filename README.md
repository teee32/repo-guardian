# Repo Guardian (`rgd`)

Repo Guardian is a lightweight Rust CLI for quick repository health checks.
It scans either a GitHub repository (`owner/repo`) or a local checkout,
produces a 0-100 health score, shows a breakdown across security,
maintenance, community, and supply-chain signals, and stores scan history for
later review.

## Features

- `rgd scan <owner/repo>` for remote GitHub scans
- `rgd scan --local <path>` for local filesystem scans
- weighted 0-100 health scoring with category breakdowns
- `--json` output for automation and scripting
- `rgd list` to inspect recent scan history
- `--fix` for local scans to generate missing `SECURITY.md`,
  `CODE_OF_CONDUCT.md`, and `CONTRIBUTING.md` from built-in templates
- optional Scorecard CLI enrichment for remote GitHub scans when `scorecard`
  is installed

## Install

### Build locally

```bash
cargo build --release
./target/release/rgd --help
```

### Install into Cargo's bin directory

```bash
cargo install --path .
rgd --help
```

## Usage

### Scan a GitHub repository

```bash
rgd scan openai/openai-rust
```

### Scan a local repository

```bash
rgd scan --local .
```

### Emit JSON

```bash
rgd scan --local . --json
```

### Generate missing local policy files

```bash
rgd scan --local . --fix --json
```

This creates supported missing files locally without overwriting existing ones,
then rescans so the output reflects the new repository state.

### View scan history

```bash
rgd list
rgd list --json --limit 10
```

## Output notes

- Remote scans use GitHub REST metadata plus standards-file checks.
- Local scans use filesystem heuristics and metadata from `Cargo.toml` when it
  is present.
- Remote scans may be rate limited when using the GitHub API anonymously.
- Scorecard is best-effort: if the `scorecard` binary is missing or fails,
  Repo Guardian continues with built-in heuristics.

## Cache and history

Scan history is stored in this order of precedence:

1. `RGD_CACHE_DIR`
2. `XDG_CACHE_HOME/rgd`
3. `$HOME/.cache/rgd`
4. `./.rgd`

## CLI reference

```text
$ rgd --help
Lightweight repository health scanner

Usage: rgd <COMMAND>

Commands:
  scan  Scan a GitHub repository or local checkout
  list  List prior scan history
  help  Print this message or the help of the given subcommand(s)
```

```text
$ rgd scan --help
Scan a GitHub repository or local checkout

Usage: rgd scan [OPTIONS] <OWNER/REPO|--local <PATH>>

Arguments:
  [OWNER/REPO]  GitHub repository in owner/repo form

Options:
      --local <PATH>  Scan a local repository path
      --fix           Generate missing local repository policy files from built-in templates
      --json          Emit machine-readable JSON
  -h, --help          Print help
```

```text
$ rgd list --help
List prior scan history

Usage: rgd list [OPTIONS]

Options:
      --json           Emit machine-readable JSON
      --limit <LIMIT>  Maximum number of history entries to show [default: 20]
  -h, --help           Print help
```
