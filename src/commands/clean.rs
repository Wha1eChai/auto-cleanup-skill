use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use serde::Serialize;

use crate::CleanArgs;
use crate::OutputFormat;
use crate::inventory::{InventoryRecord, default_metadata, default_schema_version};
use crate::output::write_output;
use crate::path_rules::normalize_path;
use crate::planner::CleanupPlan;

#[derive(Debug, Clone, Serialize)]
struct CleanTargetResult {
    path: String,
    source: String,
    planned_action: String,
    reclaimable_size_bytes: u64,
    status: String,
    kind: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct CleanOutput {
    schema_version: String,
    metadata: crate::inventory::Metadata,
    plan_path: String,
    dry_run: bool,
    deleted_count: usize,
    missing_count: usize,
    failed_count: usize,
    deleted_reclaim_bytes: u64,
    targets: Vec<CleanTargetResult>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
struct CleanSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    dry_run: bool,
    deleted_count: usize,
    missing_count: usize,
    failed_count: usize,
    deleted_reclaim_bytes: u64,
    warning_count: usize,
}

pub fn run(args: CleanArgs) -> Result<()> {
    let plan: CleanupPlan = serde_json::from_str(&fs::read_to_string(&args.plan)?)?;
    let selected = select_targets(&plan, &args.include_review_path)?;

    let mut warnings = Vec::new();
    let mut targets = Vec::new();
    for target in selected.into_values() {
        targets.push(apply_target(&target, args.dry_run, &mut warnings));
    }

    let deleted_count = targets.iter().filter(|target| target.status == "deleted").count();
    let missing_count = targets.iter().filter(|target| target.status == "missing").count();
    let failed_count = targets.iter().filter(|target| target.status == "failed").count();
    let deleted_reclaim_bytes = targets
        .iter()
        .filter(|target| target.status == "deleted")
        .map(|target| target.reclaimable_size_bytes)
        .sum();

    let output = CleanOutput {
        schema_version: default_schema_version(),
        metadata: default_metadata(),
        plan_path: args.plan.to_string_lossy().to_string(),
        dry_run: args.dry_run,
        deleted_count,
        missing_count,
        failed_count,
        deleted_reclaim_bytes,
        targets,
        warnings,
    };

    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&output)?,
        OutputFormat::Markdown => render_markdown(&output),
        OutputFormat::Summary => render_summary(&output),
    };
    write_output(args.output.as_deref(), &content)?;
    Ok(())
}

#[derive(Debug, Clone)]
struct SelectedTarget {
    record: InventoryRecord,
    source: &'static str,
}

fn select_targets(
    plan: &CleanupPlan,
    include_review_paths: &[PathBuf],
) -> Result<BTreeMap<String, SelectedTarget>> {
    let mut selected = BTreeMap::new();
    for record in &plan.safe_candidates {
        selected.insert(
            normalize_path(Path::new(&record.path)),
            SelectedTarget {
                record: record.clone(),
                source: "safe_candidate",
            },
        );
    }

    for requested_path in include_review_paths {
        let normalized = normalize_path(requested_path);
        let Some(record) = plan
            .review_candidates
            .iter()
            .find(|record| normalize_path(Path::new(&record.path)) == normalized)
        else {
            return Err(anyhow!(
                "requested review path is not present in review_candidates: {}",
                requested_path.display()
            ));
        };

        selected.insert(
            normalized,
            SelectedTarget {
                record: record.clone(),
                source: "review_candidate",
            },
        );
    }

    Ok(selected)
}

fn apply_target(
    target: &SelectedTarget,
    dry_run: bool,
    warnings: &mut Vec<String>,
) -> CleanTargetResult {
    let path = PathBuf::from(&target.record.path);
    let planned_action = target
        .record
        .recommended_action
        .map(|action| action.as_str().to_string())
        .unwrap_or_else(|| "preserve".to_string());

    if !path.is_absolute() {
        return CleanTargetResult {
            path: target.record.path.clone(),
            source: target.source.to_string(),
            planned_action,
            reclaimable_size_bytes: target.record.reclaimable_size_value(),
            status: "failed".to_string(),
            kind: None,
            error: Some("refusing to delete non-absolute path".to_string()),
        };
    }

    if !path.exists() {
        return CleanTargetResult {
            path: target.record.path.clone(),
            source: target.source.to_string(),
            planned_action,
            reclaimable_size_bytes: target.record.reclaimable_size_value(),
            status: "missing".to_string(),
            kind: None,
            error: None,
        };
    }

    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) => {
            return CleanTargetResult {
                path: target.record.path.clone(),
                source: target.source.to_string(),
                planned_action,
                reclaimable_size_bytes: target.record.reclaimable_size_value(),
                status: "failed".to_string(),
                kind: None,
                error: Some(error.to_string()),
            };
        }
    };

    let kind = if metadata.file_type().is_dir() {
        "directory".to_string()
    } else {
        "file".to_string()
    };

    if dry_run {
        return CleanTargetResult {
            path: target.record.path.clone(),
            source: target.source.to_string(),
            planned_action,
            reclaimable_size_bytes: target.record.reclaimable_size_value(),
            status: "deleted".to_string(),
            kind: Some(kind),
            error: None,
        };
    }

    match remove_path_recursive(&path) {
        Ok(()) => CleanTargetResult {
            path: target.record.path.clone(),
            source: target.source.to_string(),
            planned_action,
            reclaimable_size_bytes: target.record.reclaimable_size_value(),
            status: "deleted".to_string(),
            kind: Some(kind),
            error: None,
        },
        Err(error) => {
            warnings.push(format!("failed to delete {}: {}", path.display(), error));
            CleanTargetResult {
                path: target.record.path.clone(),
                source: target.source.to_string(),
                planned_action,
                reclaimable_size_bytes: target.record.reclaimable_size_value(),
                status: "failed".to_string(),
                kind: Some(kind),
                error: Some(error.to_string()),
            }
        }
    }
}

fn remove_path_recursive(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("failed to read metadata for {}", path.display()))?;

    if metadata.file_type().is_symlink() || metadata.is_file() {
        clear_readonly(path)?;
        return fs::remove_file(path)
            .with_context(|| format!("failed to remove file {}", path.display()));
    }

    ensure!(metadata.is_dir(), "unsupported path type {}", path.display());

    for entry in
        fs::read_dir(path).with_context(|| format!("failed to read directory {}", path.display()))?
    {
        let entry =
            entry.with_context(|| format!("failed to enumerate child under {}", path.display()))?;
        remove_path_recursive(&entry.path())?;
    }

    clear_readonly(path)?;
    fs::remove_dir(path).with_context(|| format!("failed to remove directory {}", path.display()))
}

fn clear_readonly(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("failed to read metadata for {}", path.display()))?;
    let mut permissions = metadata.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions)
            .with_context(|| format!("failed to update permissions for {}", path.display()))?;
    }
    Ok(())
}

fn render_markdown(output: &CleanOutput) -> String {
    let mut lines = Vec::new();
    lines.push("# Auto Cleanup Execution".to_string());
    lines.push(String::new());
    lines.push(format!("- Plan: `{}`", output.plan_path));
    lines.push(format!("- Dry run: `{}`", output.dry_run));
    lines.push(format!("- Deleted: `{}`", output.deleted_count));
    lines.push(format!("- Missing: `{}`", output.missing_count));
    lines.push(format!("- Failed: `{}`", output.failed_count));
    lines.push(String::new());
    lines.push("| Source | Action | Status | Reclaimable | Path |".to_string());
    lines.push("| --- | --- | --- | ---: | --- |".to_string());
    for target in &output.targets {
        lines.push(format!(
            "| {} | {} | {} | {} | `{}` |",
            target.source,
            target.planned_action,
            target.status,
            crate::inventory::human_size(target.reclaimable_size_bytes),
            target.path
        ));
    }
    if !output.warnings.is_empty() {
        lines.push(String::new());
        lines.push("## Warnings".to_string());
        lines.push(String::new());
        for warning in &output.warnings {
            lines.push(format!("- {warning}"));
        }
    }
    lines.join("\n")
}

fn render_summary(output: &CleanOutput) -> String {
    let summary = CleanSummary {
        schema_version: output.schema_version.clone(),
        generated_at: output.metadata.generated_at,
        dry_run: output.dry_run,
        deleted_count: output.deleted_count,
        missing_count: output.missing_count,
        failed_count: output.failed_count,
        deleted_reclaim_bytes: output.deleted_reclaim_bytes,
        warning_count: output.warnings.len(),
    };
    serde_json::to_string_pretty(&summary).expect("clean summary serialization should succeed")
}

