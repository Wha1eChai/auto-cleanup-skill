use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::config::ReclaimPolicy;
use crate::inventory::{
    AggregateRow, Category, InventoryRecord, Metadata, Reclaimability, RecommendedAction,
    RetentionStatus, Risk, ScanOutput, default_metadata, default_schema_version,
};
use crate::path_rules::normalize_path;
use crate::process_snapshot::ProcessSnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReclaimSummaryRow {
    pub name: String,
    pub record_count: usize,
    pub scanned_size_bytes: u64,
    pub reclaimable_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawScannedTotals {
    pub total_scanned_bytes: u64,
    pub by_tool: Vec<AggregateRow>,
    pub by_category: Vec<AggregateRow>,
    pub by_risk: Vec<AggregateRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupedReclaimTotals {
    pub safe_reclaim_bytes: u64,
    pub policy_reclaim_bytes: u64,
    pub by_tool: Vec<ReclaimSummaryRow>,
    pub by_category: Vec<ReclaimSummaryRow>,
    pub by_risk: Vec<ReclaimSummaryRow>,
    pub by_reclaimability: Vec<ReclaimSummaryRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupPlan {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub metadata: Metadata,
    pub policy: ReclaimPolicy,
    pub raw_scanned_totals: RawScannedTotals,
    pub deduped_reclaim_totals: DedupedReclaimTotals,
    pub safe_candidates: Vec<InventoryRecord>,
    pub review_candidates: Vec<InventoryRecord>,
    pub candidates: Vec<InventoryRecord>,
    pub protected: Vec<InventoryRecord>,
    pub blocked: Vec<InventoryRecord>,
    pub warnings: Vec<String>,
}

pub fn build_cleanup_plan(
    inventory: &ScanOutput,
    processes: Option<&ProcessSnapshot>,
    policy: &ReclaimPolicy,
) -> CleanupPlan {
    let mut warnings = inventory.warnings.clone();
    let mut records = inventory.records.clone();
    initialize_planning_fields(&mut records);
    mark_containers_and_dedupe_groups(&mut records);
    evaluate_reclaimability(&mut records, processes, policy);
    keep_latest_group_members(&mut records, policy);

    let candidates = planned_records(&records, |record| {
        matches!(
            record.reclaimability,
            Some(Reclaimability::Safe | Reclaimability::Conditional)
        ) && record.reclaimable_size_value() > 0
    });
    let safe_candidates = planned_records(&records, |record| {
        matches!(record.reclaimability, Some(Reclaimability::Safe))
            && record.reclaimable_size_value() > 0
    });
    let review_candidates = planned_records(&records, |record| {
        matches!(record.reclaimability, Some(Reclaimability::Conditional))
            && record.reclaimable_size_value() > 0
    });
    let protected = planned_records(&records, |record| {
        matches!(
            record.retention_status,
            Some(RetentionStatus::Active | RetentionStatus::Recent)
        )
    });
    let blocked = planned_records(&records, |record| {
        matches!(record.reclaimability, Some(Reclaimability::Blocked))
    });

    let safe_reclaim_bytes = candidates
        .iter()
        .filter(|record| matches!(record.reclaimability, Some(Reclaimability::Safe)))
        .map(InventoryRecord::reclaimable_size_value)
        .sum();
    let policy_reclaim_bytes = candidates
        .iter()
        .map(InventoryRecord::reclaimable_size_value)
        .sum();

    if inventory.records.len() != records.len() {
        warnings.push("planning record count diverged from scan record count".to_string());
    }

    CleanupPlan {
        schema_version: default_schema_version(),
        metadata: default_metadata(),
        policy: policy.clone(),
        raw_scanned_totals: RawScannedTotals {
            total_scanned_bytes: inventory
                .records
                .iter()
                .map(InventoryRecord::scanned_size_value)
                .sum(),
            by_tool: inventory.totals_by_tool.clone(),
            by_category: inventory.totals_by_category.clone(),
            by_risk: inventory.totals_by_risk.clone(),
        },
        deduped_reclaim_totals: DedupedReclaimTotals {
            safe_reclaim_bytes,
            policy_reclaim_bytes,
            by_tool: aggregate_reclaim_rows(&records, |record| record.tool.clone()),
            by_category: aggregate_reclaim_rows(&records, |record| {
                record.category.as_str().to_string()
            }),
            by_risk: aggregate_reclaim_rows(&records, |record| record.risk.as_str().to_string()),
            by_reclaimability: aggregate_reclaim_rows(&records, |record| {
                record
                    .reclaimability
                    .map(|value| value.as_str().to_string())
                    .unwrap_or_else(|| "unknown".to_string())
            }),
        },
        safe_candidates,
        review_candidates,
        candidates,
        protected,
        blocked,
        warnings,
    }
}

fn initialize_planning_fields(records: &mut [InventoryRecord]) {
    for record in records {
        record.scanned_size_bytes.get_or_insert(record.size_bytes);
        record.reclaimable_size_bytes.get_or_insert(0);
        record
            .retention_status
            .get_or_insert(RetentionStatus::NotApplicable);
        record.reclaimability.get_or_insert(Reclaimability::Blocked);
        record
            .recommended_action
            .get_or_insert(RecommendedAction::Preserve);
        if record.shell_delete_hint.is_none() {
            record.shell_delete_hint = None;
        }
        if record.shell_review_hint.is_none() {
            record.shell_review_hint = None;
        }
        record.is_container.get_or_insert(false);
        record.is_counted_in_parent.get_or_insert(false);
    }
}

fn mark_containers_and_dedupe_groups(records: &mut [InventoryRecord]) {
    let normalized_paths: Vec<String> = records
        .iter()
        .map(|record| normalize_path(Path::new(&record.path)))
        .collect();
    let raw_paths: Vec<String> = records.iter().map(|record| record.path.clone()).collect();

    for index in 0..records.len() {
        let path = &normalized_paths[index];
        let mut nearest_ancestor: Option<String> = None;
        let mut is_container = false;

        for (other_index, other_path) in normalized_paths.iter().enumerate() {
            if index == other_index {
                continue;
            }

            if is_descendant_path(path, other_path) {
                records[index].is_counted_in_parent = Some(true);
                if nearest_ancestor
                    .as_ref()
                    .is_none_or(|current| other_path.len() > current.len())
                {
                    nearest_ancestor = Some(raw_paths[other_index].clone());
                }
            }

            if is_descendant_path(other_path, path) {
                is_container = true;
            }
        }

        records[index].is_container = Some(is_container);
        if records[index].dedupe_group.is_none() {
            records[index].dedupe_group =
                records[index].duplicate_group.clone().or(nearest_ancestor);
        }
    }
}

fn evaluate_reclaimability(
    records: &mut [InventoryRecord],
    processes: Option<&ProcessSnapshot>,
    policy: &ReclaimPolicy,
) {
    for record in records {
        if record.is_container_value() {
            record.reclaimability = Some(Reclaimability::Blocked);
            record.reclaimable_size_bytes = Some(0);
            record.reclaim_reason =
                Some("container record; child records are used for reclaim estimates".to_string());
            record.retention_status = Some(RetentionStatus::NotApplicable);
            continue;
        }

        if policy.path_is_excluded(&record.path) {
            record.retention_status = Some(RetentionStatus::NotApplicable);
            record.reclaimability = Some(Reclaimability::Blocked);
            record.reclaimable_size_bytes = Some(0);
            record.retention_reason =
                Some("blocked by reclaim policy exclude_path_patterns".to_string());
            record.reclaim_reason = Some("path excluded explicitly by reclaim policy".to_string());
            record.recommended_action = Some(RecommendedAction::Preserve);
            record.shell_delete_hint = None;
            record.shell_review_hint = None;
            continue;
        }

        let active_by_process = is_active_by_process(record, processes, policy);
        let retention_days = policy.retention_days_for(&record.tool, record.category);
        let (mut retention_status, retention_reason) =
            determine_retention_status(record, active_by_process, retention_days);
        if matches!(retention_status, RetentionStatus::NotApplicable)
            && record.risk != Risk::Preserve
            && policy.path_is_included(&record.path)
        {
            retention_status = RetentionStatus::Expired;
        }
        record.retention_status = Some(retention_status);
        record.retention_reason = Some(
            if matches!(retention_status, RetentionStatus::Expired)
                && policy.path_is_included(&record.path)
                && retention_days.is_none()
                && !active_by_process
            {
                "forced into policy evaluation by include_path_patterns".to_string()
            } else {
                retention_reason
            },
        );

        let scanned_size = record.scanned_size_value();
        let (reclaimability, reclaimable_size_bytes, reclaim_reason) =
            determine_reclaimability(record, policy, retention_status, scanned_size);
        record.reclaimability = Some(reclaimability);
        record.reclaimable_size_bytes = Some(reclaimable_size_bytes);
        record.reclaim_reason = Some(reclaim_reason);
        record.recommended_action = Some(match reclaimability {
            Reclaimability::Safe => RecommendedAction::DeleteCandidate,
            Reclaimability::Conditional => RecommendedAction::ReviewCandidate,
            Reclaimability::Blocked => RecommendedAction::Preserve,
        });
        let delete_hint = powershell_delete_hint(record);
        record.shell_delete_hint = matches!(record.reclaimability, Some(Reclaimability::Safe))
            .then_some(delete_hint.clone());
        record.shell_review_hint =
            matches!(record.reclaimability, Some(Reclaimability::Conditional)).then_some(
                format!(
                    "Review this path before deletion. If confirmed, run: {}",
                    delete_hint
                ),
            );
    }
}

fn determine_retention_status(
    record: &InventoryRecord,
    active_by_process: bool,
    retention_days: Option<u64>,
) -> (RetentionStatus, String) {
    if active_by_process {
        return (
            RetentionStatus::Active,
            "protected because a related tool process is currently running".to_string(),
        );
    }

    let Some(retention_days) = retention_days else {
        return (
            RetentionStatus::NotApplicable,
            "no retention window applies to this category".to_string(),
        );
    };

    let Some(last_modified) = record.last_modified else {
        return (
            RetentionStatus::NotApplicable,
            "no last-modified timestamp available for retention evaluation".to_string(),
        );
    };

    let age = age_in_days(last_modified);
    if age < retention_days {
        (
            RetentionStatus::Recent,
            format!(
                "protected because it was modified {} days ago, within the {} day retention window",
                age, retention_days
            ),
        )
    } else {
        (
            RetentionStatus::Expired,
            format!(
                "eligible for policy review because it is older than the {} day retention window",
                retention_days
            ),
        )
    }
}

fn determine_reclaimability(
    record: &InventoryRecord,
    policy: &ReclaimPolicy,
    retention_status: RetentionStatus,
    scanned_size: u64,
) -> (Reclaimability, u64, String) {
    match record.risk {
        Risk::Preserve => (
            Reclaimability::Blocked,
            0,
            "preserve assets are blocked from reclaim planning".to_string(),
        ),
        Risk::Safe => {
            let protect_safe_when_active = matches!(
                (record.category, retention_status),
                (
                    Category::Cache
                        | Category::BrowserProfile
                        | Category::Session
                        | Category::ProjectMemory,
                    RetentionStatus::Active | RetentionStatus::Recent
                )
            );
            if protect_safe_when_active {
                return (
                    Reclaimability::Blocked,
                    0,
                    "safe asset is currently protected by activity or retention policy".to_string(),
                );
            }
            if !policy.safe_assets_reclaimable_immediately {
                return (
                    Reclaimability::Blocked,
                    0,
                    "safe assets are not reclaimable under the current policy".to_string(),
                );
            }
            (
                Reclaimability::Safe,
                scanned_size,
                "safe asset reclaimable immediately".to_string(),
            )
        }
        Risk::Caution => match record.category {
            Category::ExtensionPackage if record.duplicate_group.is_none() => (
                Reclaimability::Blocked,
                0,
                "installed extension directories are blocked by default".to_string(),
            ),
            Category::GitArtifact if record.git_owner_type.as_deref() != Some("tool_owned") => (
                Reclaimability::Blocked,
                0,
                "git metadata without confirmed tool ownership is blocked".to_string(),
            ),
            Category::GitArtifact => reclaim_when_expired(retention_status, scanned_size),
            Category::BrowserProfile
            | Category::ProjectMemory
            | Category::Session
            | Category::Cache
            | Category::ExtensionPackage => reclaim_when_expired(retention_status, scanned_size),
            Category::Logs => (
                Reclaimability::Conditional,
                scanned_size,
                "logs are reclaimable, but this path is marked caution by classification"
                    .to_string(),
            ),
        },
    }
}

fn reclaim_when_expired(
    retention_status: RetentionStatus,
    scanned_size: u64,
) -> (Reclaimability, u64, String) {
    match retention_status {
        RetentionStatus::Expired => (
            Reclaimability::Conditional,
            scanned_size,
            "caution asset is outside its retention window".to_string(),
        ),
        RetentionStatus::Active => (
            Reclaimability::Blocked,
            0,
            "caution asset is currently active".to_string(),
        ),
        RetentionStatus::Recent => (
            Reclaimability::Blocked,
            0,
            "caution asset is still within its retention window".to_string(),
        ),
        RetentionStatus::NotApplicable => (
            Reclaimability::Blocked,
            0,
            "caution asset is blocked because no retention signal is available".to_string(),
        ),
    }
}

fn keep_latest_group_members(records: &mut [InventoryRecord], policy: &ReclaimPolicy) {
    if policy.keep_latest_groups == 0 {
        return;
    }

    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if record.risk != Risk::Caution {
            continue;
        }
        if let Some(group) = &record.dedupe_group {
            groups.entry(group.clone()).or_default().push(index);
        }
    }

    for indices in groups.into_values() {
        if indices.len() <= policy.keep_latest_groups {
            continue;
        }

        let mut sorted = indices;
        sorted.sort_by(|left, right| {
            let left_modified = records[*left]
                .last_modified
                .unwrap_or(DateTime::<Utc>::from(std::time::UNIX_EPOCH));
            let right_modified = records[*right]
                .last_modified
                .unwrap_or(DateTime::<Utc>::from(std::time::UNIX_EPOCH));
            right_modified.cmp(&left_modified)
        });

        for index in sorted.into_iter().take(policy.keep_latest_groups) {
            if matches!(
                records[index].reclaimability,
                Some(Reclaimability::Conditional)
            ) {
                records[index].reclaimability = Some(Reclaimability::Blocked);
                records[index].reclaimable_size_bytes = Some(0);
                records[index].retention_status = Some(RetentionStatus::Recent);
                records[index].retention_reason =
                    Some("protected as one of the latest grouped assets".to_string());
                records[index].reclaim_reason =
                    Some("blocked because policy keeps the latest grouped assets".to_string());
            }
        }
    }
}

fn planned_records<F>(records: &[InventoryRecord], predicate: F) -> Vec<InventoryRecord>
where
    F: Fn(&InventoryRecord) -> bool,
{
    let mut selected = records
        .iter()
        .filter(|record| predicate(record))
        .cloned()
        .collect::<Vec<_>>();
    selected.sort_by(|left, right| {
        right
            .reclaimable_size_value()
            .cmp(&left.reclaimable_size_value())
            .then_with(|| left.path.cmp(&right.path))
    });
    selected
}

fn aggregate_reclaim_rows<F>(records: &[InventoryRecord], key_fn: F) -> Vec<ReclaimSummaryRow>
where
    F: Fn(&InventoryRecord) -> String,
{
    let mut rows: BTreeMap<String, (usize, u64, u64)> = BTreeMap::new();
    for record in records {
        if record.is_container_value() {
            continue;
        }
        let key = key_fn(record);
        let entry = rows.entry(key).or_insert((0, 0, 0));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(record.scanned_size_value());
        entry.2 = entry.2.saturating_add(record.reclaimable_size_value());
    }

    let mut aggregated = rows
        .into_iter()
        .map(
            |(name, (record_count, scanned_size_bytes, reclaimable_size_bytes))| {
                ReclaimSummaryRow {
                    name,
                    record_count,
                    scanned_size_bytes,
                    reclaimable_size_bytes,
                }
            },
        )
        .collect::<Vec<_>>();
    aggregated.sort_by(|left, right| {
        right
            .reclaimable_size_bytes
            .cmp(&left.reclaimable_size_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    aggregated
}

fn is_descendant_path(candidate: &str, parent: &str) -> bool {
    candidate != parent && candidate.starts_with(&(parent.to_string() + "\\"))
}

fn age_in_days(last_modified: DateTime<Utc>) -> u64 {
    let age = Utc::now().signed_duration_since(last_modified);
    age.num_days().max(0) as u64
}

fn is_active_by_process(
    record: &InventoryRecord,
    processes: Option<&ProcessSnapshot>,
    policy: &ReclaimPolicy,
) -> bool {
    let Some(processes) = processes else {
        return false;
    };
    if !policy.protect_if_process_running(&record.tool, record.category) {
        return false;
    }

    let families = tool_process_families(&record.tool);
    if families.is_empty() {
        return false;
    }

    let category_allows_process_protection = matches!(
        record.category,
        Category::Session | Category::ProjectMemory | Category::BrowserProfile | Category::Cache
    );
    if !category_allows_process_protection {
        return false;
    }

    processes
        .totals_by_family
        .iter()
        .any(|row| families.contains(&row.family.as_str()) && row.process_count > 0)
}

fn tool_process_families(tool: &str) -> &'static [&'static str] {
    match tool {
        "vscode" => &["Code"],
        "codex" => &["Codex"],
        "claude" | "claude_desk" => &["claude"],
        "trae" => &["Trae"],
        "deepv" => &["deepv"],
        _ => &[],
    }
}

fn powershell_delete_hint(record: &InventoryRecord) -> String {
    let escaped_path = record.path.replace('\'', "''");
    if record.kind.eq_ignore_ascii_case("file") {
        format!("Remove-Item -LiteralPath '{}' -Force", escaped_path)
    } else {
        format!(
            "Remove-Item -LiteralPath '{}' -Recurse -Force",
            escaped_path
        )
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Duration, Utc};

    use crate::config::ReclaimPolicy;
    use crate::inventory::{
        Category, InventoryRecord, Reclaimability, RetentionStatus, Risk, ScanOutput, ScanSettings,
        default_metadata,
    };
    use crate::process_snapshot::ProcessSnapshot;

    use super::build_cleanup_plan;

    fn policy() -> ReclaimPolicy {
        serde_json::from_str(
            r#"{
                "safe_assets_reclaimable_immediately": true,
                "current_process_protection": true,
                "keep_latest_groups": 1,
                "preset_name": "test",
                "category_retention_days": {
                    "session": 30,
                    "project_memory": 30,
                    "browser_profile": 14
                },
                "include_path_patterns": [],
                "exclude_path_patterns": [],
                "tool_overrides": []
            }"#,
        )
        .unwrap()
    }

    fn record(
        path: &str,
        category: Category,
        risk: Risk,
        last_modified: Option<DateTime<Utc>>,
    ) -> InventoryRecord {
        InventoryRecord {
            tool: "claude".to_string(),
            category,
            risk,
            path: path.to_string(),
            exists: true,
            kind: "directory".to_string(),
            size_bytes: 100,
            notes: None,
            source_rule: None,
            parent_tool: None,
            version: None,
            duplicate_group: None,
            git_owner_type: None,
            last_modified,
            children_count: 0,
            scanned_size_bytes: Some(100),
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
        }
    }

    fn scan_output(records: Vec<InventoryRecord>) -> ScanOutput {
        ScanOutput {
            schema_version: crate::inventory::default_schema_version(),
            metadata: default_metadata(),
            settings: ScanSettings {
                include_git_artifacts: true,
                include_extension_duplicates: true,
                top_n: 10,
            },
            totals_by_tool: vec![],
            totals_by_category: vec![],
            totals_by_risk: vec![],
            records,
            warnings: vec![],
        }
    }

    #[test]
    fn safe_logs_are_reclaimable_immediately() {
        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude\debug",
                Category::Logs,
                Risk::Safe,
                None,
            )]),
            None,
            &policy(),
        );
        assert_eq!(plan.deduped_reclaim_totals.safe_reclaim_bytes, 100);
    }

    #[test]
    fn recent_sessions_are_protected() {
        let recent = Utc::now() - Duration::days(2);
        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude\sessions",
                Category::Session,
                Risk::Caution,
                Some(recent),
            )]),
            None,
            &policy(),
        );
        assert_eq!(plan.protected.len(), 1);
        assert_eq!(
            plan.protected[0].retention_status,
            Some(RetentionStatus::Recent)
        );
    }

    #[test]
    fn expired_sessions_are_conditional_reclaimable() {
        let old = Utc::now() - Duration::days(45);
        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude\sessions",
                Category::Session,
                Risk::Caution,
                Some(old),
            )]),
            None,
            &policy(),
        );
        assert_eq!(plan.candidates.len(), 1);
        assert_eq!(
            plan.candidates[0].reclaimability,
            Some(Reclaimability::Conditional)
        );
    }

    #[test]
    fn preserve_assets_are_blocked() {
        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude",
                Category::ProjectMemory,
                Risk::Preserve,
                None,
            )]),
            None,
            &policy(),
        );
        assert_eq!(plan.blocked.len(), 1);
    }

    #[test]
    fn active_safe_cache_is_protected() {
        let recent = Utc::now() - Duration::days(1);
        let mut item = record(
            r"C:\Users\Test\AppData\Roaming\my-claude-code-desk",
            Category::Cache,
            Risk::Safe,
            Some(recent),
        );
        item.tool = "claude_desk".to_string();

        let processes = ProcessSnapshot {
            schema_version: crate::inventory::default_schema_version(),
            metadata: default_metadata(),
            records: vec![],
            totals_by_family: vec![crate::process_snapshot::ProcessGroupSummary {
                family: "claude".to_string(),
                process_count: 1,
                total_working_set_bytes: 1,
                total_private_memory_bytes: 1,
            }],
        };

        let plan = build_cleanup_plan(&scan_output(vec![item]), Some(&processes), &policy());
        assert_eq!(plan.candidates.len(), 0);
        assert_eq!(plan.protected.len(), 1);
    }

    #[test]
    fn excluded_paths_are_blocked() {
        let policy: ReclaimPolicy = serde_json::from_str(
            r#"{
                "safe_assets_reclaimable_immediately": true,
                "current_process_protection": true,
                "keep_latest_groups": 1,
                "preset_name": "test",
                "category_retention_days": {},
                "include_path_patterns": [],
                "exclude_path_patterns": ["\\\\\\.claude\\\\debug($|\\\\)"],
                "tool_overrides": []
            }"#,
        )
        .unwrap();

        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude\debug",
                Category::Logs,
                Risk::Safe,
                None,
            )]),
            None,
            &policy,
        );
        assert_eq!(plan.candidates.len(), 0);
        assert_eq!(plan.blocked.len(), 1);
    }

    #[test]
    fn include_patterns_do_not_override_preserve() {
        let policy: ReclaimPolicy = serde_json::from_str(
            r#"{
                "safe_assets_reclaimable_immediately": true,
                "current_process_protection": true,
                "keep_latest_groups": 1,
                "preset_name": "test",
                "category_retention_days": {},
                "include_path_patterns": ["real-repo"],
                "exclude_path_patterns": [],
                "tool_overrides": []
            }"#,
        )
        .unwrap();

        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\real-repo",
                Category::ProjectMemory,
                Risk::Preserve,
                None,
            )]),
            None,
            &policy,
        );
        assert_eq!(plan.candidates.len(), 0);
        assert_eq!(plan.blocked.len(), 1);
    }

    #[test]
    fn recommended_action_matches_reclaimability() {
        let old = Utc::now() - Duration::days(45);
        let plan = build_cleanup_plan(
            &scan_output(vec![record(
                r"C:\Users\Test\.claude\sessions",
                Category::Session,
                Risk::Caution,
                Some(old),
            )]),
            None,
            &policy(),
        );
        assert_eq!(
            plan.candidates[0].recommended_action,
            Some(crate::inventory::RecommendedAction::ReviewCandidate)
        );
        assert!(plan.candidates[0].shell_review_hint.is_some());
    }

    #[test]
    fn safe_and_review_candidates_are_split() {
        let old = Utc::now() - Duration::days(45);
        let safe_item = record(
            r"C:\Users\Test\.claude\debug",
            Category::Logs,
            Risk::Safe,
            None,
        );
        let review_item = record(
            r"C:\Users\Test\.claude\sessions",
            Category::Session,
            Risk::Caution,
            Some(old),
        );

        let plan = build_cleanup_plan(&scan_output(vec![safe_item, review_item]), None, &policy());
        assert_eq!(plan.safe_candidates.len(), 1);
        assert_eq!(plan.review_candidates.len(), 1);
        assert!(plan.safe_candidates[0].shell_delete_hint.is_some());
    }

    #[test]
    fn container_records_do_not_double_count_reclaim_space() {
        let parent = record(
            r"C:\Users\Test\AppData\Roaming\Code",
            Category::ProjectMemory,
            Risk::Preserve,
            None,
        );
        let mut child = record(
            r"C:\Users\Test\AppData\Roaming\Code\CachedExtensionVSIXs",
            Category::ExtensionPackage,
            Risk::Safe,
            None,
        );
        child.size_bytes = 40;
        child.scanned_size_bytes = Some(40);

        let plan = build_cleanup_plan(&scan_output(vec![parent, child]), None, &policy());
        assert_eq!(plan.deduped_reclaim_totals.safe_reclaim_bytes, 40);
    }
}
