# Repo Guardian

[English](./README.md) | [简体中文](./README.zh-CN.md)

[![CI](https://github.com/teee32/repo-guardian/actions/workflows/ci.yml/badge.svg)](https://github.com/teee32/repo-guardian/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)
[![GitHub release](https://img.shields.io/github/v/release/teee32/repo-guardian)](https://github.com/teee32/repo-guardian/releases)

**Repo Guardian** is a tiny local-first CLI that tells you how healthy a GitHub repository looks in seconds.

GitHub: https://github.com/teee32/repo-guardian

- **Pure CLI** — no dashboard, no cloud backend
- **Local first** — cached GitHub data, useful even when offline
- **Fast UX** — color, scores, focused advice, optional JSON
- **Practical fixes** — generate the missing boring-but-important repo files

## Why it exists

Maintainers usually know something is off long before they know **what** to fix first.
Repo Guardian compresses that into one command:

- a clear `0-100` health score
- security / community / supply-chain / maintenance breakdown
- the top fixes that move the score fastest

## Install

### From source

```bash
cargo install --path .
```

### Homebrew (macOS Apple Silicon)

```bash
brew install teee32/repo-guardian/repo-guardian
```

Tap repo: https://github.com/teee32/homebrew-repo-guardian

### Planned crates.io install

```bash
cargo install repo-guardian
```

The binary name is `rgd`.

## Quick start

```bash
rgd scan --local .
rgd scan rust-lang/cargo --json
rgd scan --local . --fix
rgd list
```

## Example commands

### Scan a remote repo

```bash
rgd scan rust-lang/cargo
rgd scan https://github.com/rust-lang/cargo
```

### Scan a local repo

```bash
rgd scan --local ./my-project
```

### Auto-fix missing maintainer files

```bash
rgd scan --local ./my-project --fix
```

### JSON output

```bash
rgd scan rust-lang/cargo --json
```

### Cache control

```bash
rgd scan rust-lang/cargo --cache 1800
```

### List previous scans

```bash
rgd list
rgd list --json
```

## What it checks

- Overall health score (0-100)
- Security / community / supply-chain / maintenance breakdown
- Scorecard CLI integration with graceful fallback
- GitHub signals: stars, recent commit, open issues, PR response time
- Missing maintainer files: `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `LICENSE`, `dependabot`, CI workflow

## Optional setup

- `GITHUB_TOKEN` — use a token for higher GitHub API rate limits
- `.repo-guardian.toml` — optional local config

Example config:

```toml
cache_ttl_secs = 3600
github_token = "ghp_..."
```

## Community support

If you want to share feedback, ask questions, or show off reports, you're welcome to post on **Linux.do**:

- https://linux.do/

## Distribution notes

- `scorecard` is optional. If it is missing, fails, or times out, Repo Guardian falls back to a local heuristic score and records the reason in the report.
- `--fix` only modifies local repositories and never overwrites existing files.
- Cache lives in `$XDG_CACHE_HOME/repo-guardian` or `$HOME/.cache/repo-guardian` by default.
- Current local release builds stay small at roughly **3 MB**.
- Warm startup stays fast for `--help`, `list`, and local scans.
- The current Homebrew tap ships the `aarch64-apple-darwin` release artifact.

## Development

```bash
cargo fmt
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo doc --no-deps
cargo package
```
