use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::config::CompiledRule;
use crate::output::SCHEMA_VERSION;
use crate::path_rules::{ResolvedToolPath, normalize_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Cache,
    Session,
    ProjectMemory,
    GitArtifact,
    ExtensionPackage,
    BrowserProfile,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Safe,
    Caution,
    Preserve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetentionStatus {
    Active,
    Recent,
    Expired,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reclaimability {
    Safe,
    Conditional,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendedAction {
    DeleteCandidate,
    ReviewCandidate,
    Preserve,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Cache => "cache",
            Category::Session => "session",
            Category::ProjectMemory => "project_memory",
            Category::GitArtifact => "git_artifact",
            Category::ExtensionPackage => "extension_package",
            Category::BrowserProfile => "browser_profile",
            Category::Logs => "logs",
        }
    }
}

impl Risk {
    pub fn as_str(self) -> &'static str {
        match self {
            Risk::Safe => "safe",
            Risk::Caution => "caution",
            Risk::Preserve => "preserve",
        }
    }
}

impl RetentionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RetentionStatus::Active => "active",
            RetentionStatus::Recent => "recent",
            RetentionStatus::Expired => "expired",
            RetentionStatus::NotApplicable => "not_applicable",
        }
    }
}

impl Reclaimability {
    pub fn as_str(self) -> &'static str {
        match self {
            Reclaimability::Safe => "safe",
            Reclaimability::Conditional => "conditional",
            Reclaimability::Blocked => "blocked",
        }
    }
}

impl RecommendedAction {
    pub fn as_str(self) -> &'static str {
        match self {
            RecommendedAction::DeleteCandidate => "delete_candidate",
            RecommendedAction::ReviewCandidate => "review_candidate",
            RecommendedAction::Preserve => "preserve",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metadata {
    pub generated_at: DateTime<Utc>,
    pub host_os: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSettings {
    pub include_git_artifacts: bool,
    pub include_extension_duplicates: bool,
    pub top_n: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregateRow {
    pub name: String,
    pub total_size_bytes: u64,
    pub record_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryRecord {
    pub tool: String,
    pub category: Category,
    pub risk: Risk,
    pub path: String,
    pub exists: bool,
    pub kind: String,
    pub size_bytes: u64,
    pub notes: Option<String>,
    pub source_rule: Option<String>,
    pub parent_tool: Option<String>,
    pub version: Option<String>,
    pub duplicate_group: Option<String>,
    pub git_owner_type: Option<String>,
    pub last_modified: Option<DateTime<Utc>>,
    pub children_count: u64,
    #[serde(default)]
    pub scanned_size_bytes: Option<u64>,
    #[serde(default)]
    pub reclaimable_size_bytes: Option<u64>,
    #[serde(default)]
    pub retention_status: Option<RetentionStatus>,
    #[serde(default)]
    pub reclaimability: Option<Reclaimability>,
    #[serde(default)]
    pub reclaim_reason: Option<String>,
    #[serde(default)]
    pub retention_reason: Option<String>,
    #[serde(default)]
    pub is_container: Option<bool>,
    #[serde(default)]
    pub is_counted_in_parent: Option<bool>,
    #[serde(default)]
    pub dedupe_group: Option<String>,
    #[serde(default)]
    pub recommended_action: Option<RecommendedAction>,
    #[serde(default)]
    pub shell_delete_hint: Option<String>,
    #[serde(default)]
    pub shell_review_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutput {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub metadata: Metadata,
    pub settings: ScanSettings,
    pub records: Vec<InventoryRecord>,
    pub totals_by_tool: Vec<AggregateRow>,
    pub totals_by_category: Vec<AggregateRow>,
    pub totals_by_risk: Vec<AggregateRow>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Classification {
    pub category: Category,
    pub risk: Risk,
    pub notes: Option<String>,
    pub source_rule: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PathStats {
    pub exists: bool,
    pub kind: String,
    pub size_bytes: u64,
    pub last_modified: Option<DateTime<Utc>>,
    pub children_count: u64,
    pub warnings: Vec<String>,
}

pub fn default_metadata() -> Metadata {
    Metadata {
        generated_at: Utc::now(),
        host_os: std::env::consts::OS.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

pub fn default_schema_version() -> String {
    SCHEMA_VERSION.to_string()
}

pub fn classify_path(path: &Path, rules: &[CompiledRule]) -> Classification {
    let normalized = normalize_path(path);
    if let Some(rule) = rules.iter().find(|rule| rule.regex.is_match(&normalized)) {
        return Classification {
            category: rule.category,
            risk: rule.risk,
            notes: rule.notes.clone(),
            source_rule: Some(rule.raw_pattern.clone()),
        };
    }

    Classification {
        category: Category::ProjectMemory,
        risk: Risk::Preserve,
        notes: Some("default preserve classification".to_string()),
        source_rule: Some("default_preserve".to_string()),
    }
}

pub fn collect_path_stats(path: &Path) -> Result<PathStats> {
    if !path.exists() {
        return Ok(PathStats {
            exists: false,
            kind: "missing".to_string(),
            size_bytes: 0,
            last_modified: None,
            children_count: 0,
            warnings: Vec::new(),
        });
    }

    let metadata = fs::metadata(path)?;
    let kind = if metadata.is_dir() {
        "directory".to_string()
    } else {
        "file".to_string()
    };
    let last_modified = metadata.modified().ok().map(DateTime::<Utc>::from);

    if metadata.is_file() {
        return Ok(PathStats {
            exists: true,
            kind,
            size_bytes: metadata.len(),
            last_modified,
            children_count: 1,
            warnings: Vec::new(),
        });
    }

    let mut size_bytes = 0_u64;
    let mut children_count = 0_u64;
    let mut warnings = Vec::new();

    for entry in WalkDir::new(path).follow_links(false) {
        match entry {
            Ok(entry) => {
                if entry.path() == path {
                    continue;
                }
                children_count += 1;
                if entry.file_type().is_file() {
                    match entry.metadata() {
                        Ok(file_metadata) => {
                            size_bytes = size_bytes.saturating_add(file_metadata.len())
                        }
                        Err(error) => warnings.push(format!(
                            "failed to read metadata for {}: {}",
                            entry.path().display(),
                            error
                        )),
                    }
                }
            }
            Err(error) => warnings.push(format!("walk error under {}: {}", path.display(), error)),
        }
    }

    Ok(PathStats {
        exists: true,
        kind,
        size_bytes,
        last_modified,
        children_count,
        warnings,
    })
}

pub fn record_from_path(
    tool_path: &ResolvedToolPath,
    rules: &[CompiledRule],
) -> Result<(InventoryRecord, Vec<String>)> {
    let stats = collect_path_stats(&tool_path.expanded_path)?;
    let classification = classify_path(&tool_path.expanded_path, rules);
    let notes = tool_path
        .notes
        .clone()
        .or_else(|| classification.notes.clone());

    let record = InventoryRecord {
        tool: tool_path.tool.clone(),
        category: classification.category,
        risk: classification.risk,
        path: tool_path.expanded_path.to_string_lossy().to_string(),
        exists: stats.exists,
        kind: if stats.exists {
            tool_path.kind.clone()
        } else {
            stats.kind
        },
        size_bytes: stats.size_bytes,
        notes,
        source_rule: classification.source_rule,
        parent_tool: None,
        version: None,
        duplicate_group: None,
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
        dedupe_group: None,
        recommended_action: None,
        shell_delete_hint: None,
        shell_review_hint: None,
    };

    Ok((record, stats.warnings))
}

pub fn aggregate_by<F>(records: &[InventoryRecord], key_fn: F) -> Vec<AggregateRow>
where
    F: Fn(&InventoryRecord) -> String,
{
    let mut rows: BTreeMap<String, (u64, usize)> = BTreeMap::new();
    for record in records {
        let key = key_fn(record);
        let entry = rows.entry(key).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(record.size_bytes);
        entry.1 += 1;
    }

    let mut aggregated: Vec<_> = rows
        .into_iter()
        .map(|(name, (total_size_bytes, record_count))| AggregateRow {
            name,
            total_size_bytes,
            record_count,
        })
        .collect();
    aggregated.sort_by(|left, right| {
        right
            .total_size_bytes
            .cmp(&left.total_size_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    aggregated
}

pub fn totals_by_tool(records: &[InventoryRecord]) -> Vec<AggregateRow> {
    aggregate_by(records, |record| record.tool.clone())
}

pub fn totals_by_category(records: &[InventoryRecord]) -> Vec<AggregateRow> {
    aggregate_by(records, |record| record.category.as_str().to_string())
}

pub fn totals_by_risk(records: &[InventoryRecord]) -> Vec<AggregateRow> {
    aggregate_by(records, |record| record.risk.as_str().to_string())
}

pub fn human_size(size_bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;

    if size_bytes as f64 >= GIB {
        format!("{:.2} GiB", size_bytes as f64 / GIB)
    } else {
        format!("{:.2} MiB", size_bytes as f64 / MIB)
    }
}

impl InventoryRecord {
    pub fn scanned_size_value(&self) -> u64 {
        self.scanned_size_bytes.unwrap_or(self.size_bytes)
    }

    pub fn reclaimable_size_value(&self) -> u64 {
        self.reclaimable_size_bytes.unwrap_or(0)
    }

    pub fn is_container_value(&self) -> bool {
        self.is_container.unwrap_or(false)
    }
}

pub fn make_scan_output(
    settings: ScanSettings,
    records: Vec<InventoryRecord>,
    warnings: Vec<String>,
) -> ScanOutput {
    ScanOutput {
        schema_version: default_schema_version(),
        metadata: default_metadata(),
        settings,
        totals_by_tool: totals_by_tool(&records),
        totals_by_category: totals_by_category(&records),
        totals_by_risk: totals_by_risk(&records),
        records,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use regex::Regex;

    use crate::config::CompiledRule;

    use super::{Category, Risk, classify_path};

    fn rule(pattern: &str, category: Category, risk: Risk) -> CompiledRule {
        CompiledRule {
            raw_pattern: pattern.to_string(),
            regex: Regex::new(pattern).unwrap(),
            category,
            risk,
            notes: None,
        }
    }

    #[test]
    fn classifies_debug_as_safe_logs() {
        let rules = vec![rule(r"\\\.claude\\debug($|\\)", Category::Logs, Risk::Safe)];
        let classification = classify_path(Path::new(r"C:\Users\Test\.claude\debug"), &rules);
        assert_eq!(classification.category, Category::Logs);
        assert_eq!(classification.risk, Risk::Safe);
    }

    #[test]
    fn classifies_workspace_storage_as_caution() {
        let rules = vec![rule(
            r"\\appdata\\roaming\\code\\user\\workspacestorage($|\\)",
            Category::ProjectMemory,
            Risk::Caution,
        )];
        let classification = classify_path(
            Path::new(r"C:\Users\Test\AppData\Roaming\Code\User\workspaceStorage"),
            &rules,
        );
        assert_eq!(classification.category, Category::ProjectMemory);
        assert_eq!(classification.risk, Risk::Caution);
    }

    #[test]
    fn defaults_to_preserve_when_no_rule_matches() {
        let classification = classify_path(Path::new(r"C:\Users\Test\real-repo"), &[]);
        assert_eq!(classification.risk, Risk::Preserve);
    }
}
