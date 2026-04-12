use crate::error::{AppError, AppResult};
use crate::model::{LocalSummary, MissingFile};
use crate::time::age_in_days;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct LocalRepoInspection {
    pub summary: LocalSummary,
}

#[derive(Debug, Clone, Copy)]
pub struct RequiredFile {
    pub key: &'static str,
    pub suggested_path: &'static str,
    pub description: &'static str,
    pub auto_fixable: bool,
    pub alternatives: &'static [&'static str],
}

pub const REQUIRED_FILES: &[RequiredFile] = &[
    RequiredFile {
        key: "security-policy",
        suggested_path: "SECURITY.md",
        description: "Add a clear security reporting policy.",
        auto_fixable: true,
        alternatives: &["SECURITY.md", ".github/SECURITY.md"],
    },
    RequiredFile {
        key: "code-of-conduct",
        suggested_path: "CODE_OF_CONDUCT.md",
        description: "Add contributor expectations early.",
        auto_fixable: true,
        alternatives: &["CODE_OF_CONDUCT.md", ".github/CODE_OF_CONDUCT.md"],
    },
    RequiredFile {
        key: "contributing-guide",
        suggested_path: "CONTRIBUTING.md",
        description: "Document how maintainers expect patches and issues.",
        auto_fixable: true,
        alternatives: &["CONTRIBUTING.md", ".github/CONTRIBUTING.md"],
    },
    RequiredFile {
        key: "license",
        suggested_path: "LICENSE",
        description: "Add an explicit license so downstream users know the rules.",
        auto_fixable: false,
        alternatives: &["LICENSE", "LICENSE.md", "LICENSE.txt"],
    },
    RequiredFile {
        key: "dependabot",
        suggested_path: ".github/dependabot.yml",
        description: "Automate dependency hygiene.",
        auto_fixable: true,
        alternatives: &[".github/dependabot.yml", ".github/dependabot.yaml"],
    },
    RequiredFile {
        key: "ci-workflow",
        suggested_path: ".github/workflows/ci.yml",
        description: "Run tests and clippy on every push.",
        auto_fixable: true,
        alternatives: &[
            ".github/workflows/ci.yml",
            ".github/workflows/ci.yaml",
            ".github/workflows/test.yml",
        ],
    },
];

pub fn inspect(path: &Path) -> AppResult<LocalRepoInspection> {
    let canonical = path
        .canonicalize()
        .map_err(|_| AppError::Message(format!("local path does not exist: {}", path.display())))?;

    let is_git_repo = git_output(&canonical, ["rev-parse", "--is-inside-work-tree"]).is_ok();
    let detected_remote = git_output(&canonical, ["config", "--get", "remote.origin.url"]).ok();
    let last_local_commit_at = git_output(&canonical, ["log", "-1", "--format=%cI"]).ok();
    let last_local_commit_age_days = last_local_commit_at.as_deref().and_then(age_in_days);

    let missing_files = REQUIRED_FILES
        .iter()
        .filter(|required| {
            !required
                .alternatives
                .iter()
                .any(|entry| canonical.join(entry).exists())
        })
        .map(|required| MissingFile {
            key: required.key.to_string(),
            suggested_path: required.suggested_path.to_string(),
            description: required.description.to_string(),
            auto_fixable: required.auto_fixable,
        })
        .collect();

    Ok(LocalRepoInspection {
        summary: LocalSummary {
            repo_root: Some(canonical.display().to_string()),
            is_git_repo,
            detected_remote,
            last_local_commit_at,
            last_local_commit_age_days,
            missing_files,
        },
    })
}

pub fn detect_repo_root(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn git_output<const N: usize>(path: &Path, args: [&str; N]) -> AppResult<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(AppError::Message(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::REQUIRED_FILES;

    #[test]
    fn required_files_include_security() {
        assert!(REQUIRED_FILES
            .iter()
            .any(|entry| entry.suggested_path == "SECURITY.md"));
    }
}
