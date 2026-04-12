# Repo Guardian

**Repo Guardian** is a tiny local-first CLI that tells you how healthy a GitHub repository looks in seconds.

GitHub: https://github.com/teee32/repo-guardian

- **Pure CLI** — no dashboard, no cloud backend
- **Local first** — cached GitHub data, useful even when offline
- **Fast UX** — color, scores, focused advice, optional JSON
- **Practical fixes** — generate the missing boring-but-important repo files

## Install

From the repo today:

```bash
cargo install --path .
```

Once published to crates.io, the intended install command is:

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

## Usage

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

## Notes

- `scorecard` is optional. If it is missing, fails, or times out, Repo Guardian falls back to a local heuristic score and records the reason in the report.
- `--fix` only modifies local repositories and never overwrites existing files.
- Cache lives in `$XDG_CACHE_HOME/repo-guardian` or `$HOME/.cache/repo-guardian` by default.

## Development

```bash
cargo fmt
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo doc --no-deps
```

## Release notes

- Current release binary stays small (around 3 MB in local release builds).
- Warm startup stays fast for `--help`, `list`, and local scans.
