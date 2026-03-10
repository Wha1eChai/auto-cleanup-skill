use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;

use crate::inventory::{Category, Risk};

#[derive(Debug, Clone, Deserialize)]
pub struct ToolPathConfig {
    pub tool: String,
    pub path: String,
    pub notes: Option<String>,
    pub kind: Option<String>,
    #[serde(default)]
    pub scan_git_artifacts: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClassificationRuleDef {
    pub pattern: String,
    pub category: Category,
    pub risk: Risk,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ToolPathsFile {
    tool_paths: Vec<ToolPathConfig>,
}

#[derive(Debug, Deserialize)]
struct ClassificationRulesFile {
    rules: Vec<ClassificationRuleDef>,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub raw_pattern: String,
    pub regex: Regex,
    pub category: Category,
    pub risk: Risk,
    pub notes: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config_dir: PathBuf,
    pub tool_paths: Vec<ToolPathConfig>,
    pub classification_rules: Vec<CompiledRule>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct ToolRetentionOverride {
    pub tool: String,
    pub category: Option<Category>,
    pub retention_days: Option<u64>,
    pub protect_if_process_running: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct ReclaimPolicy {
    pub safe_assets_reclaimable_immediately: bool,
    pub current_process_protection: bool,
    pub keep_latest_groups: usize,
    #[serde(default)]
    pub preset_name: Option<String>,
    pub category_retention_days: std::collections::BTreeMap<String, u64>,
    #[serde(default)]
    pub include_path_patterns: Vec<String>,
    #[serde(default)]
    pub exclude_path_patterns: Vec<String>,
    #[serde(default)]
    pub tool_overrides: Vec<ToolRetentionOverride>,
}

pub fn load_from_dir(config_dir: &Path) -> Result<LoadedConfig> {
    let tool_paths_path = config_dir.join("windows_paths.json");
    let classification_rules_path = config_dir.join("classification_rules.json");

    let tool_paths = fs::read_to_string(&tool_paths_path)
        .with_context(|| format!("failed to read {}", tool_paths_path.display()))?;
    let classification_rules = fs::read_to_string(&classification_rules_path)
        .with_context(|| format!("failed to read {}", classification_rules_path.display()))?;

    let tool_paths_file: ToolPathsFile =
        serde_json::from_str(&tool_paths).context("failed to parse windows_paths.json")?;
    let classification_rules_file: ClassificationRulesFile =
        serde_json::from_str(&classification_rules)
            .context("failed to parse classification_rules.json")?;

    let compiled_rules = classification_rules_file
        .rules
        .into_iter()
        .map(|rule| {
            let regex = Regex::new(&rule.pattern)
                .with_context(|| format!("invalid classification rule regex {}", rule.pattern))?;
            Ok(CompiledRule {
                raw_pattern: rule.pattern,
                regex,
                category: rule.category,
                risk: rule.risk,
                notes: rule.notes,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(LoadedConfig {
        config_dir: config_dir.to_path_buf(),
        tool_paths: tool_paths_file.tool_paths,
        classification_rules: compiled_rules,
    })
}

pub fn load_reclaim_policy(path: &Path) -> Result<ReclaimPolicy> {
    let content =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    let policy = serde_json::from_str(&content)
        .with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(policy)
}

impl ReclaimPolicy {
    pub fn retention_days_for(&self, tool: &str, category: Category) -> Option<u64> {
        if let Some(override_days) = self
            .tool_overrides
            .iter()
            .find(|entry| {
                entry.tool == tool && entry.category.is_none_or(|value| value == category)
            })
            .and_then(|entry| entry.retention_days)
        {
            return Some(override_days);
        }

        self.category_retention_days.get(category.as_str()).copied()
    }

    pub fn protect_if_process_running(&self, tool: &str, category: Category) -> bool {
        if let Some(value) = self
            .tool_overrides
            .iter()
            .find(|entry| {
                entry.tool == tool && entry.category.is_none_or(|candidate| candidate == category)
            })
            .and_then(|entry| entry.protect_if_process_running)
        {
            return value;
        }

        self.current_process_protection
    }

    pub fn path_is_excluded(&self, path: &str) -> bool {
        let normalized = path.replace('/', "\\").to_lowercase();
        self.exclude_path_patterns.iter().any(|pattern| {
            regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(&normalized))
        })
    }

    pub fn path_is_included(&self, path: &str) -> bool {
        let normalized = path.replace('/', "\\").to_lowercase();
        self.include_path_patterns.iter().any(|pattern| {
            regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(&normalized))
        })
    }
}
