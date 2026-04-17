use std::fs;

use anyhow::{Result, ensure};

use crate::OutputFormat;
use crate::PlanArgs;
use crate::config::load_reclaim_policy;
use crate::drive_audit::DriveAuditOutput;
use crate::inventory::{InventoryRecord, ScanOutput, ScanSettings, human_size, make_scan_output};
use crate::output::{SCHEMA_VERSION, write_output};
use crate::planner::{CleanupPlan, ReclaimSummaryRow, build_cleanup_plan};
use crate::process_snapshot::ProcessSnapshot;

#[derive(Debug, serde::Serialize)]
struct PlanSummaryItem {
    tool: String,
    category: crate::inventory::Category,
    path: String,
    reclaimable_size_bytes: u64,
    recommended_action: crate::inventory::RecommendedAction,
}

#[derive(Debug, serde::Serialize)]
struct CleanupPlanSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    safe_reclaim_bytes: u64,
    policy_reclaim_bytes: u64,
    top_candidates: Vec<PlanSummaryItem>,
    top_protected: Vec<PlanSummaryItem>,
    warning_count: usize,
}

pub fn run(args: PlanArgs) -> Result<()> {
    ensure!(
        args.inventory.is_some() || args.drive_audit.is_some(),
        "at least one of --inventory or --drive-audit must be provided"
    );

    let scan_output = match &args.inventory {
        Some(path) => Some(serde_json::from_str::<ScanOutput>(
            &fs::read_to_string(path)?,
        )?),
        None => None,
    };
    let drive_output = match &args.drive_audit {
        Some(path) => Some(serde_json::from_str::<DriveAuditOutput>(
            &fs::read_to_string(path)?,
        )?),
        None => None,
    };
    let processes = match &args.processes {
        Some(path) => Some(serde_json::from_str::<ProcessSnapshot>(
            &fs::read_to_string(path)?,
        )?),
        None => None,
    };
    let policy = load_reclaim_policy(&args.policy)?;

    let inventory = merge_inputs(scan_output, drive_output);
    let plan = build_cleanup_plan(&inventory, processes.as_ref(), &policy);
    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&plan)?,
        OutputFormat::Markdown => render_plan_report(&plan),
        OutputFormat::Summary => serde_json::to_string_pretty(&make_summary(&plan))?,
    };
    write_output(args.output.as_deref(), &content)?;

    if let Some(markdown) = &args.markdown {
        fs::write(markdown, render_plan_report(&plan))?;
    }

    Ok(())
}

fn merge_inputs(
    scan_output: Option<ScanOutput>,
    drive_output: Option<DriveAuditOutput>,
) -> ScanOutput {
    let mut records = Vec::new();
    let mut warnings = Vec::new();

    if let Some(scan) = &scan_output {
        records.extend(scan.records.clone());
        warnings.extend(scan.warnings.clone());
    }

    if let Some(drive) = &drive_output {
        records.extend(drive_candidates_to_records(drive));
        warnings.extend(drive.warnings.clone());
    }

    if let Some(scan) = scan_output {
        make_scan_output(scan.settings, records, warnings)
    } else {
        make_scan_output(
            ScanSettings {
                include_git_artifacts: false,
                include_extension_duplicates: false,
                top_n: 20,
            },
            records,
            warnings,
        )
    }
}

fn drive_candidates_to_records(drive: &DriveAuditOutput) -> Vec<InventoryRecord> {
    drive
        .candidate_paths
        .iter()
        .map(|candidate| InventoryRecord {
            tool: format!("drive_audit:{}", candidate.rule_id),
            category: candidate.category,
            risk: candidate.risk,
            path: candidate.path.clone(),
            exists: true,
            kind: "directory".to_string(),
            size_bytes: candidate.size_bytes,
            notes: Some(candidate.rationale.clone()),
            source_rule: Some(candidate.rule_id.clone()),
            parent_tool: None,
            version: None,
            duplicate_group: None,
            git_owner_type: None,
            last_modified: None,
            children_count: candidate.file_count,
            scanned_size_bytes: Some(candidate.size_bytes),
            reclaimable_size_bytes: None,
            retention_status: None,
            reclaimability: None,
            reclaim_reason: None,
            retention_reason: None,
            is_container: Some(false),
            is_counted_in_parent: Some(false),
            dedupe_group: None,
            recommended_action: Some(candidate.recommended_action),
            shell_delete_hint: None,
            shell_review_hint: None,
        })
        .collect()
}

fn make_summary(plan: &CleanupPlan) -> CleanupPlanSummary {
    let mut top_protected = plan.protected.clone();
    top_protected.sort_by(|left, right| {
        right
            .scanned_size_value()
            .cmp(&left.scanned_size_value())
            .then_with(|| left.path.cmp(&right.path))
    });

    CleanupPlanSummary {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at: plan.metadata.generated_at,
        safe_reclaim_bytes: plan.deduped_reclaim_totals.safe_reclaim_bytes,
        policy_reclaim_bytes: plan.deduped_reclaim_totals.policy_reclaim_bytes,
        top_candidates: plan
            .candidates
            .iter()
            .take(10)
            .map(to_summary_item)
            .collect(),
        top_protected: top_protected.iter().take(10).map(to_summary_item).collect(),
        warning_count: plan.warnings.len(),
    }
}

fn to_summary_item(record: &InventoryRecord) -> PlanSummaryItem {
    PlanSummaryItem {
        tool: record.tool.clone(),
        category: record.category,
        path: record.path.clone(),
        reclaimable_size_bytes: record.reclaimable_size_value(),
        recommended_action: record
            .recommended_action
            .unwrap_or(crate::inventory::RecommendedAction::Preserve),
    }
}

pub fn render_plan_report(plan: &CleanupPlan) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Cleanup Plan".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Generated at `{}` with conservative retention-aware planning.",
        plan.metadata.generated_at
    ));
    lines.push(String::new());

    lines.push("## Raw Scanned Totals".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Total scanned size: {}",
        human_size(plan.raw_scanned_totals.total_scanned_bytes)
    ));
    lines.push(String::new());
    lines.extend(render_summary_table(&plan.raw_scanned_totals.by_tool));
    lines.push(String::new());

    lines.push("## Reclaim Estimates".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Safe reclaim estimate: {}",
        human_size(plan.deduped_reclaim_totals.safe_reclaim_bytes)
    ));
    lines.push(format!(
        "- Policy reclaim estimate: {}",
        human_size(plan.deduped_reclaim_totals.policy_reclaim_bytes)
    ));
    lines.push(String::new());

    lines.push("## Largest Reclaim Candidates".to_string());
    lines.push(String::new());
    lines.extend(render_record_table(&plan.candidates));
    lines.push(String::new());

    lines.push("## Protected Recent Assets".to_string());
    lines.push(String::new());
    if plan.protected.is_empty() {
        lines.push("No protected recent assets.".to_string());
    } else {
        lines.extend(render_record_table(&plan.protected));
    }
    lines.push(String::new());

    lines.push("## Blocked Assets".to_string());
    lines.push(String::new());
    if plan.blocked.is_empty() {
        lines.push("No blocked assets.".to_string());
    } else {
        lines.extend(render_record_table(&plan.blocked));
    }
    lines.push(String::new());

    lines.push("## Reclaim Summaries".to_string());
    lines.push(String::new());
    lines.push("### By Tool".to_string());
    lines.extend(render_reclaim_summary_table(
        &plan.deduped_reclaim_totals.by_tool,
    ));
    lines.push(String::new());
    lines.push("### By Category".to_string());
    lines.extend(render_reclaim_summary_table(
        &plan.deduped_reclaim_totals.by_category,
    ));
    lines.push(String::new());
    lines.push("### By Reclaimability".to_string());
    lines.extend(render_reclaim_summary_table(
        &plan.deduped_reclaim_totals.by_reclaimability,
    ));
    lines.push(String::new());

    lines.push("## Double-Count Prevention Notes".to_string());
    lines.push(String::new());
    lines.push(
        "- Container paths are not counted as reclaimable when more specific child records exist."
            .to_string(),
    );
    lines.push(
        "- Reclaim estimates use deduped leaf candidates instead of naive path-total summation."
            .to_string(),
    );
    lines.push(String::new());

    if !plan.warnings.is_empty() {
        lines.push("## Warnings".to_string());
        lines.push(String::new());
        for warning in &plan.warnings {
            lines.push(format!("- {warning}"));
        }
    }

    lines.join("\n")
}

fn render_record_table(records: &[InventoryRecord]) -> Vec<String> {
    if records.is_empty() {
        return vec!["No entries.".to_string()];
    }
    let mut lines = Vec::new();
    lines.push(
        "| Tool | Category | Retention | Reclaimability | Action | Reclaimable | Path | Reason |"
            .to_string(),
    );
    lines.push("| --- | --- | --- | --- | --- | ---: | --- | --- |".to_string());
    for record in records {
        lines.push(format!(
            "| {} | {:?} | {} | {} | {} | {} | `{}` | {} |",
            record.tool,
            record.category,
            record
                .retention_status
                .map(|value| value.as_str().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            record
                .reclaimability
                .map(|value| value.as_str().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            record
                .recommended_action
                .map(|value| value.as_str().to_string())
                .unwrap_or_else(|| "preserve".to_string()),
            human_size(record.reclaimable_size_value()),
            record.path,
            record
                .reclaim_reason
                .clone()
                .unwrap_or_else(|| "n/a".to_string())
        ));
    }
    lines
}

fn render_summary_table(rows: &[crate::inventory::AggregateRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Name | Records | Scanned Size |".to_string());
    lines.push("| --- | ---: | ---: |".to_string());
    for row in rows {
        lines.push(format!(
            "| {} | {} | {} |",
            row.name,
            row.record_count,
            human_size(row.total_size_bytes)
        ));
    }
    lines
}

fn render_reclaim_summary_table(rows: &[ReclaimSummaryRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Name | Records | Scanned Size | Reclaimable Size |".to_string());
    lines.push("| --- | ---: | ---: | ---: |".to_string());
    for row in rows {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            row.name,
            row.record_count,
            human_size(row.scanned_size_bytes),
            human_size(row.reclaimable_size_bytes)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use crate::config::ReclaimPolicy;
    use crate::planner::build_cleanup_plan;

    use super::{make_summary, render_plan_report};

    #[test]
    fn markdown_mentions_reclaim_estimates() {
        let inventory: crate::inventory::ScanOutput =
            serde_json::from_str(include_str!("../../fixtures/windows_sample_inventory.json"))
                .unwrap();
        let policy: ReclaimPolicy =
            serde_json::from_str(include_str!("../../config/reclaim_policy.json")).unwrap();
        let plan = build_cleanup_plan(&inventory, None, &policy);
        let markdown = render_plan_report(&plan);
        assert!(markdown.contains("Safe reclaim estimate"));
        assert!(markdown.contains("Policy reclaim estimate"));
    }

    #[test]
    fn summary_contains_reclaim_totals() {
        let inventory: crate::inventory::ScanOutput =
            serde_json::from_str(include_str!("../../fixtures/windows_sample_inventory.json"))
                .unwrap();
        let policy: ReclaimPolicy =
            serde_json::from_str(include_str!("../../config/reclaim_policy.json")).unwrap();
        let plan = build_cleanup_plan(&inventory, None, &policy);
        let summary = make_summary(&plan);
        assert!(summary.safe_reclaim_bytes <= summary.policy_reclaim_bytes);
        assert_eq!(summary.schema_version, crate::output::SCHEMA_VERSION);
    }
}
