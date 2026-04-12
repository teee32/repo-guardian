use std::fs;
use std::path::{Path, PathBuf};

use crate::app::AppResult;
use crate::model::RepoFiles;

const SECURITY_TEMPLATE: &str = include_str!("../templates/SECURITY.md");
const CODE_OF_CONDUCT_TEMPLATE: &str = include_str!("../templates/CODE_OF_CONDUCT.md");
const CONTRIBUTING_TEMPLATE: &str = include_str!("../templates/CONTRIBUTING.md");

pub fn apply_local_fixes(
    root: &Path,
    project_name: &str,
    files: &RepoFiles,
) -> AppResult<Vec<PathBuf>> {
    let mut created = Vec::new();

    if !files.security_policy {
        maybe_write_template(
            root,
            Path::new("SECURITY.md"),
            SECURITY_TEMPLATE,
            project_name,
            &mut created,
        )?;
    }
    if !files.code_of_conduct {
        maybe_write_template(
            root,
            Path::new("CODE_OF_CONDUCT.md"),
            CODE_OF_CONDUCT_TEMPLATE,
            project_name,
            &mut created,
        )?;
    }
    if !files.contributing {
        maybe_write_template(
            root,
            Path::new("CONTRIBUTING.md"),
            CONTRIBUTING_TEMPLATE,
            project_name,
            &mut created,
        )?;
    }

    Ok(created)
}

fn maybe_write_template(
    root: &Path,
    relative_path: &Path,
    template: &str,
    project_name: &str,
    created: &mut Vec<PathBuf>,
) -> AppResult<()> {
    let output_path = root.join(relative_path);
    if output_path.exists() {
        return Ok(());
    }

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let body = template.replace("{{project_name}}", project_name);
    fs::write(&output_path, body)?;
    created.push(relative_path.to_path_buf());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::apply_local_fixes;
    use crate::model::RepoFiles;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn creates_missing_policy_templates_without_overwriting_existing_files() {
        let root = temp_repo_root("policy-templates");
        fs::write(root.join("CODE_OF_CONDUCT.md"), "existing conduct").expect("write existing");

        let created =
            apply_local_fixes(&root, "demo-project", &RepoFiles::default()).expect("apply fixes");

        assert!(root.join("SECURITY.md").is_file());
        assert!(root.join("CONTRIBUTING.md").is_file());
        assert_eq!(
            fs::read_to_string(root.join("CODE_OF_CONDUCT.md")).expect("read conduct"),
            "existing conduct"
        );
        assert_eq!(
            created,
            vec![
                PathBuf::from("SECURITY.md"),
                PathBuf::from("CONTRIBUTING.md")
            ]
        );

        fs::remove_dir_all(root).expect("cleanup temp repo");
    }

    #[test]
    fn templates_include_project_name() {
        let root = temp_repo_root("project-name");
        let created =
            apply_local_fixes(&root, "rgd-demo", &RepoFiles::default()).expect("apply fixes");

        assert_eq!(created.len(), 3);
        let security = fs::read_to_string(root.join("SECURITY.md")).expect("read security");
        assert!(security.contains("rgd-demo"));

        fs::remove_dir_all(root).expect("cleanup temp repo");
    }

    fn temp_repo_root(suffix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("repo-guardian-{suffix}-{unique}"));
        fs::create_dir_all(&root).expect("create temp repo");
        root
    }
}
