use crate::error::AppResult;
use crate::model::{GeneratedFile, MissingFile};
use std::fs;
use std::path::Path;

pub fn apply_templates(
    repo_root: &Path,
    missing_files: &[MissingFile],
    repo_name: &str,
) -> AppResult<Vec<GeneratedFile>> {
    let mut generated = Vec::new();
    for missing in missing_files.iter().filter(|missing| missing.auto_fixable) {
        let path = repo_root.join(&missing.suggested_path);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, template_for(&missing.key, repo_name))?;
        generated.push(GeneratedFile {
            path: missing.suggested_path.clone(),
            action: "created".to_string(),
        });
    }
    Ok(generated)
}

fn template_for(key: &str, repo_name: &str) -> String {
    match key {
        "security-policy" => format!(
            "# Security Policy\n\nThanks for helping keep **{repo_name}** safe.\n\n## Reporting a vulnerability\n\nPlease open a private security report through GitHub Security Advisories if available, or email the maintainer directly before public disclosure.\n\n## Response target\n\n- Initial acknowledgement: within 72 hours\n- Status update: within 7 days\n- Fix or mitigation plan: as soon as validated\n"
        ),
        "code-of-conduct" => "# Code of Conduct\n\n## Our standard\n\nBe respectful, assume good intent, and help keep discussions constructive.\n\n## Enforcement\n\nReport unacceptable behavior privately to the maintainers.\n\n## Scope\n\nThis policy applies to issues, pull requests, discussions, and release communications.\n".to_string(),
        "contributing-guide" => "# Contributing\n\n## Before you start\n\n- Search existing issues and pull requests\n- Keep changes focused\n- Add tests when behavior changes\n\n## Pull requests\n\n1. Explain the problem\n2. Describe the fix\n3. Include verification steps\n\n## Local checks\n\n```bash\ncargo fmt\ncargo test\ncargo clippy -- -D warnings\n```\n".to_string(),
        "dependabot" => "version: 2\nupdates:\n  - package-ecosystem: \"cargo\"\n    directory: \"/\"\n    schedule:\n      interval: weekly\n".to_string(),
        "ci-workflow" => "name: CI\n\non:\n  push:\n  pull_request:\n\njobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: dtolnay/rust-toolchain@stable\n      - uses: Swatinem/rust-cache@v2\n      - run: cargo fmt --check\n      - run: cargo clippy --all-targets --all-features -- -D warnings\n      - run: cargo test\n".to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_templates, template_for};
    use crate::model::MissingFile;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn security_template_mentions_reporting() {
        let content = template_for("security-policy", "repo-guardian");
        assert!(content.contains("Reporting a vulnerability"));
    }

    #[test]
    fn apply_templates_creates_only_missing_auto_fixable_files() {
        let root = temp_path("apply");
        let missing = vec![
            MissingFile {
                key: "security-policy".to_string(),
                suggested_path: "SECURITY.md".to_string(),
                description: "security".to_string(),
                auto_fixable: true,
            },
            MissingFile {
                key: "license".to_string(),
                suggested_path: "LICENSE".to_string(),
                description: "license".to_string(),
                auto_fixable: false,
            },
        ];
        let created = apply_templates(&root, &missing, "repo-guardian").expect("apply");
        assert_eq!(created.len(), 1);
        assert!(root.join("SECURITY.md").exists());
        assert!(!root.join("LICENSE").exists());
    }

    #[test]
    fn apply_templates_does_not_overwrite_existing_file() {
        let root = temp_path("overwrite");
        fs::create_dir_all(&root).expect("mkdir");
        fs::write(root.join("SECURITY.md"), "custom").expect("write");
        let missing = vec![MissingFile {
            key: "security-policy".to_string(),
            suggested_path: "SECURITY.md".to_string(),
            description: "security".to_string(),
            auto_fixable: true,
        }];
        let created = apply_templates(&root, &missing, "repo-guardian").expect("apply");
        assert!(created.is_empty());
        assert_eq!(
            fs::read_to_string(root.join("SECURITY.md")).expect("read"),
            "custom"
        );
    }

    fn temp_path(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("repo-guardian-fix-{label}-{suffix}"));
        let _ = std::fs::remove_dir_all(&path);
        path
    }
}
