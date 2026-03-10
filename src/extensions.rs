use std::cmp::Ordering;
use std::collections::BTreeMap;

use anyhow::Result;
use regex::Regex;

use crate::inventory::{Category, InventoryRecord, Risk, collect_path_stats};
use crate::path_rules::ResolvedToolPath;

#[derive(Debug, Clone)]
struct ExtensionVersion {
    base: String,
    version: String,
    path: std::path::PathBuf,
}

pub fn discover_duplicate_extension_records(
    root: &ResolvedToolPath,
) -> Result<Vec<InventoryRecord>> {
    if !root.expanded_path.exists() {
        return Ok(Vec::new());
    }

    let versioned_dirs = collect_versioned_dirs(root)?;
    let mut grouped: BTreeMap<String, Vec<ExtensionVersion>> = BTreeMap::new();
    for versioned_dir in versioned_dirs {
        grouped
            .entry(versioned_dir.base.clone())
            .or_default()
            .push(versioned_dir);
    }

    let mut records = Vec::new();
    for (base, mut versions) in grouped {
        if versions.len() < 2 {
            continue;
        }
        versions.sort_by(|left, right| compare_versions(&left.version, &right.version));
        let latest_version = versions
            .last()
            .map(|item| item.version.clone())
            .unwrap_or_default();
        for version in versions
            .into_iter()
            .filter(|version| version.version != latest_version)
        {
            let stats = collect_path_stats(&version.path)?;
            records.push(InventoryRecord {
                tool: root.tool.clone(),
                category: Category::ExtensionPackage,
                risk: Risk::Safe,
                path: version.path.to_string_lossy().to_string(),
                exists: stats.exists,
                kind: stats.kind,
                size_bytes: stats.size_bytes,
                notes: Some("older duplicate VS Code extension version".to_string()),
                source_rule: Some("extension_duplicate".to_string()),
                parent_tool: Some(root.tool.clone()),
                version: Some(version.version),
                duplicate_group: Some(base.clone()),
                git_owner_type: None,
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
                dedupe_group: Some(base.clone()),
                recommended_action: None,
                shell_delete_hint: None,
                shell_review_hint: None,
            });
        }
    }

    Ok(records)
}

fn collect_versioned_dirs(root: &ResolvedToolPath) -> Result<Vec<ExtensionVersion>> {
    let regex = Regex::new(r"^(?P<base>.+)-(?P<version>\d[\w\.\-]*)$").unwrap();
    let mut items = Vec::new();
    for entry in std::fs::read_dir(&root.expanded_path)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(captures) = regex.captures(&name) {
            items.push(ExtensionVersion {
                base: captures["base"].to_string(),
                version: captures["version"].to_string(),
                path: entry.path(),
            });
        }
    }
    Ok(items)
}

fn compare_versions(left: &str, right: &str) -> Ordering {
    let left_parts = tokenize_version(left);
    let right_parts = tokenize_version(right);
    for (left_part, right_part) in left_parts.iter().zip(right_parts.iter()) {
        let ordering = match (left_part.parse::<u64>(), right_part.parse::<u64>()) {
            (Ok(left_number), Ok(right_number)) => left_number.cmp(&right_number),
            _ => left_part.cmp(right_part),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    left_parts.len().cmp(&right_parts.len())
}

fn tokenize_version(version: &str) -> Vec<String> {
    version.split(['.', '-', '_']).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::compare_versions;
    use std::cmp::Ordering;

    #[test]
    fn compares_versions_numerically() {
        assert_eq!(
            compare_versions("2.1.70-win32-x64", "2.1.71-win32-x64"),
            Ordering::Less
        );
    }
}
