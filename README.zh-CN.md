# Repo Guardian

[English](./README.md) | [简体中文](./README.zh-CN.md)

[![CI](https://github.com/teee32/repo-guardian/actions/workflows/ci.yml/badge.svg)](https://github.com/teee32/repo-guardian/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)
[![GitHub release](https://img.shields.io/github/v/release/teee32/repo-guardian)](https://github.com/teee32/repo-guardian/releases)

**Repo Guardian** 是一个极轻量、Local-first 的 CLI 工具，能在几秒内告诉你一个 GitHub 仓库到底健不健康。

GitHub：https://github.com/teee32/repo-guardian

- **纯 CLI** —— 不做 Dashboard，不依赖云端后端
- **本地优先** —— GitHub 数据可缓存，离线也依然有用
- **终端体验好** —— 彩色分数、重点建议、支持 JSON 输出
- **修复建议直接** —— 自动生成那些重要但常被忽略的维护文件

## 它为什么存在

维护者通常能感觉到仓库“哪里不太对”，但很难第一时间知道 **应该先修什么**。
Repo Guardian 把这件事压缩成一条命令：

- 一个清晰的 `0-100` 健康分
- 安全 / 社区 / 供应链 / 维护度分解
- 最值得优先处理的修复建议

## 安装

### 从源码安装

```bash
cargo install --path .
```

### Homebrew 安装（macOS Apple Silicon）

```bash
brew install teee32/repo-guardian/repo-guardian
```

Tap 仓库： https://github.com/teee32/homebrew-repo-guardian

### 计划中的 crates.io 安装方式

```bash
cargo install repo-guardian
```

二进制命令名是 `rgd`。

## 快速开始

```bash
rgd scan --local .
rgd scan rust-lang/cargo --json
rgd scan --local . --fix
rgd list
```

## 常用命令

### 扫描远程仓库

```bash
rgd scan rust-lang/cargo
rgd scan https://github.com/rust-lang/cargo
```

### 扫描本地仓库

```bash
rgd scan --local ./my-project
```

### 自动补齐缺失的维护文件

```bash
rgd scan --local ./my-project --fix
```

### 输出 JSON

```bash
rgd scan rust-lang/cargo --json
```

### 控制缓存时间

```bash
rgd scan rust-lang/cargo --cache 1800
```

### 查看历史扫描记录

```bash
rgd list
rgd list --json
```

## 它会检查什么

- 总体健康分（0-100）
- 安全 / 社区 / 供应链 / 维护度四项分解
- Scorecard CLI 集成，以及不可用时的平滑降级
- GitHub 指标：stars、最近提交、open issues、PR 响应时间
- 常见缺失文件：`SECURITY.md`、`CODE_OF_CONDUCT.md`、`CONTRIBUTING.md`、`LICENSE`、`dependabot`、CI 工作流

## 可选配置

- `GITHUB_TOKEN` —— 提高 GitHub API rate limit
- `.repo-guardian.toml` —— 本地配置文件

示例：

```toml
cache_ttl_secs = 3600
github_token = "ghp_..."
```

## 社区支持

如果你想提问题、反馈体验、晒报告，欢迎来 **Linux.do** 交流：

- https://linux.do/

## 分发说明

- `scorecard` 是可选项。如果它缺失、失败或超时，Repo Guardian 会自动回退到本地启发式评分，并在报告里说明原因。
- `--fix` 只会修改本地仓库，而且不会覆盖已有文件。
- 默认缓存目录在 `$XDG_CACHE_HOME/repo-guardian` 或 `$HOME/.cache/repo-guardian`。
- 当前本地 release 构建体积大约 **3 MB**。
- `--help`、`list` 和本地扫描的热启动都很快。
- 当前 Homebrew tap 提供的是 `aarch64-apple-darwin` 发行产物。

## 开发

```bash
cargo fmt
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo doc --no-deps
cargo package
```
