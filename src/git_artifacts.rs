use anyhow::Result;
use walkdir::WalkDir;

use crate::config::CompiledRule;
use crate::inventory::{Category, InventoryRecord, Risk, classify_path, collect_path_stats};
use crate::path_rules::ResolvedToolPath;

pub fn discover_git_artifacts(
    root: &ResolvedToolPath,
    rules: &[CompiledRule],
) -> Result<(Vec<InventoryRecord>, Vec<String>)> {
    if !root.scan_git_artifacts || !root.expanded_path.exists() {
        return Ok((Vec::new(), Vec::new()));
    }

    let mut records = Vec::new();
    let mut warnings = Vec::new();

    for entry in WalkDir::new(&root.expanded_path).follow_links(false) {
        match entry {
            Ok(entry) => {
                if entry.file_type().is_dir()
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(".git")
                {
                    let stats = collect_path_stats(entry.path())?;
                    let classification = classify_path(entry.path(), rules);
                    let owner_type = if is_tool_owned_git(&entry.path().to_string_lossy()) {
                        "tool_owned"
                    } else {
                        "unknown"
                    };
                    let risk = if classification.risk == Risk::Preserve {
                        Risk::Caution
                    } else {
                        classification.risk
                    };
                    records.push(InventoryRecord {
                        tool: root.tool.clone(),
                        category: Category::GitArtifact,
                        risk,
                        path: entry.path().to_string_lossy().to_string(),
                        exists: stats.exists,
                        kind: stats.kind,
                        size_bytes: stats.size_bytes,
                        notes: Some("tool-owned git metadata snapshot".to_string()),
                        source_rule: Some("tool_owned_git".to_string()),
                        parent_tool: Some(root.tool.clone()),
                        version: None,
                        duplicate_group: None,
                        git_owner_type: Some(owner_type.to_string()),
                        last_modified: stats.last_modified,
                        children_count: stats.children_count,
                        scanned_size_bytes: Some(stats.size_bytes),
                        reclaimable_size_bytes: None,
                        retention_status: None,
                        reclaimability: None,
                        reclaim_reason: None,
                        retention_reason: None,
                        is_container: Some(false),
                        is_counted_in_parent: Some(false),
                        dedupe_group: None,
                        recommended_action: None,
                        shell_delete_hint: None,
                        shell_review_hint: None,
                    });
                }
            }
            Err(error) => warnings.push(format!(
                "git artifact walk error under {}: {}",
                root.expanded_path.display(),
                error
            )),
        }
    }

    Ok((records, warnings))
}

pub fn is_tool_owned_git(path: &str) -> bool {
    let normalized = path.replace('/', "\\").to_lowercase();
    normalized.contains(r"\.deepv\history\")
        || normalized.contains(r"\.deepv\tmp\")
        || normalized.contains(r"\appdata\roaming\trae\modulardata\ai-agent\snapshot\")
        || normalized.contains(r"\appdata\roaming\code\user\globalstorage\")
        || normalized.contains(r"\.claude\plugins\")
        || normalized.contains(r"\.ccs\shared\plugins\")
}

#[cfg(test)]
mod tests {
    use super::is_tool_owned_git;

    #[test]
    fn identifies_deepv_history_git_as_tool_owned() {
        assert!(is_tool_owned_git(
            r"C:\Users\Test\.deepv\history\abc123\.git"
        ));
    }

    #[test]
    fn ignores_normal_repo_git() {
        assert!(!is_tool_owned_git(r"C:\Users\Test\src\my-repo\.git"));
    }
}
