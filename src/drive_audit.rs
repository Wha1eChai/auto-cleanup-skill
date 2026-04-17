use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use walkdir::WalkDir;

use crate::inventory::{Category, Metadata, RecommendedAction, Risk, default_metadata, default_schema_version};
use crate::path_rules::normalize_path;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct DriveUsageRow {
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct LargeFileRow {
    pub path: String,
    pub size_bytes: u64,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct DriveCandidateRow {
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub category: Category,
    pub risk: Risk,
    pub recommended_action: RecommendedAction,
    pub rationale: String,
    pub rule_id: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct DriveAuditOutput {
    pub schema_version: String,
    pub metadata: Metadata,
    pub root: String,
    pub total_scanned_bytes: u64,
    pub scanned_file_count: u64,
    pub top_level: Vec<DriveUsageRow>,
    pub hotspots: Vec<DriveUsageRow>,
    pub top_files: Vec<LargeFileRow>,
    pub candidate_paths: Vec<DriveCandidateRow>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct Aggregate {
    size_bytes: u64,
    file_count: u64,
}

#[derive(Debug, Clone)]
struct CandidateAggregate {
    path: String,
    size_bytes: u64,
    file_count: u64,
    category: Category,
    risk: Risk,
    recommended_action: RecommendedAction,
    rationale: &'static str,
    rule_id: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct HeuristicRule {
    id: &'static str,
    segments: &'static [&'static str],
    category: Category,
    risk: Risk,
    rationale: &'static str,
}

const HEURISTIC_RULES: &[HeuristicRule] = &[
    // ── Package manager caches (safe) ──
    HeuristicRule {
        id: "npm_cache",
        segments: &["npm-cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "npm cache is rebuildable",
    },
    HeuristicRule {
        id: "pnpm_cache",
        segments: &["pnpm-cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "pnpm cache is rebuildable",
    },
    HeuristicRule {
        id: "pnpm_store",
        segments: &["pnpm", "store"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "pnpm store can be repopulated",
    },
    HeuristicRule {
        id: "pnpm_store_hidden",
        segments: &[".pnpm-store"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "pnpm store can be repopulated",
    },
    HeuristicRule {
        id: "yarn_cache",
        segments: &[".yarn", "cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Yarn cache is rebuildable",
    },
    HeuristicRule {
        id: "cargo_registry_cache",
        segments: &[".cargo", "registry", "cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Cargo download cache is rebuildable",
    },
    HeuristicRule {
        id: "cargo_registry_src",
        segments: &[".cargo", "registry", "src"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Cargo extracted sources are rebuildable",
    },
    HeuristicRule {
        id: "gradle_caches",
        segments: &[".gradle", "caches"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Gradle caches are rebuildable",
    },
    HeuristicRule {
        id: "gradle_wrapper_dists",
        segments: &[".gradle", "wrapper", "dists"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Gradle wrapper distributions can be re-downloaded",
    },
    // ── Build / lint caches (safe) ──
    HeuristicRule {
        id: "python_cache",
        segments: &["__pycache__"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Python bytecode caches are rebuildable",
    },
    HeuristicRule {
        id: "pytest_cache",
        segments: &[".pytest_cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "pytest cache is rebuildable",
    },
    HeuristicRule {
        id: "ruff_cache",
        segments: &[".ruff_cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "ruff cache is rebuildable",
    },
    HeuristicRule {
        id: "mypy_cache",
        segments: &[".mypy_cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "mypy cache is rebuildable",
    },
    HeuristicRule {
        id: "next_cache",
        segments: &[".next", "cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Next.js cache is rebuildable",
    },
    HeuristicRule {
        id: "parcel_cache",
        segments: &[".parcel-cache"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Parcel cache is rebuildable",
    },
    HeuristicRule {
        id: "turbo_cache",
        segments: &[".turbo"],
        category: Category::Cache,
        risk: Risk::Safe,
        rationale: "Turbo cache is rebuildable",
    },
    // ── Dependency / build directories (caution) ──
    HeuristicRule {
        id: "node_modules",
        segments: &["node_modules"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "dependencies can usually be restored, but active projects may rely on them",
    },
    HeuristicRule {
        id: "rust_target",
        segments: &["target"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "Rust build outputs are rebuildable, but may be needed for active worktrees",
    },
    HeuristicRule {
        id: "js_dist",
        segments: &["dist"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "distribution bundles are often rebuildable, but may also be release artifacts",
    },
    HeuristicRule {
        id: "build_output",
        segments: &["build"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "build outputs are often rebuildable, but may be intentionally kept",
    },
    HeuristicRule {
        id: "python_venv",
        segments: &[".venv"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "virtual environments are rebuildable, but recreation may be time-consuming",
    },
    HeuristicRule {
        id: "python_venv_named",
        segments: &["venv"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "virtual environments are rebuildable, but recreation may be time-consuming",
    },
    HeuristicRule {
        id: "coverage",
        segments: &["coverage"],
        category: Category::Logs,
        risk: Risk::Caution,
        rationale: "coverage outputs are usually disposable, but may be part of reports you want to keep",
    },
    // ── Temporary / staging directories (caution) ──
    HeuristicRule {
        id: "temp_dir",
        segments: &["temp"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "temporary directories often contain disposable files, but may still hold in-progress exports",
    },
    HeuristicRule {
        id: "tmp_dir",
        segments: &["tmp"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "temporary directories often contain disposable files, but may still hold in-progress exports",
    },
    // ── User data directories (caution) ──
    HeuristicRule {
        id: "download_dir",
        segments: &["download"],
        category: Category::ProjectMemory,
        risk: Risk::Caution,
        rationale: "download folders often contain staged installers and media copies that need review",
    },
    HeuristicRule {
        id: "downloads_dir",
        segments: &["downloads"],
        category: Category::ProjectMemory,
        risk: Risk::Caution,
        rationale: "download folders often contain staged installers and media copies that need review",
    },
    HeuristicRule {
        id: "archive_dir",
        segments: &["archive"],
        category: Category::ProjectMemory,
        risk: Risk::Caution,
        rationale: "archive folders may contain old copies worth reviewing before deletion",
    },
    HeuristicRule {
        id: "archives_dir",
        segments: &["archives"],
        category: Category::ProjectMemory,
        risk: Risk::Caution,
        rationale: "archive folders may contain old copies worth reviewing before deletion",
    },
    HeuristicRule {
        id: "backup_dir",
        segments: &["backup"],
        category: Category::ProjectMemory,
        risk: Risk::Caution,
        rationale: "backup folders can be large and redundant, but should be reviewed before deletion",
    },
    // ── App-specific caches (caution) ──
    HeuristicRule {
        id: "baidu_download",
        segments: &["baidunetdiskdownload"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "cloud-drive download staging folders often contain removable copies",
    },
    HeuristicRule {
        id: "qq_temp",
        segments: &["qq_temp"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "messaging temp folders often contain disposable media caches",
    },
    HeuristicRule {
        id: "video_cache",
        segments: &["videocache"],
        category: Category::Cache,
        risk: Risk::Caution,
        rationale: "video cache folders are often disposable, but may affect offline playback",
    },
];

pub fn audit_drive(root: &Path, top_n: usize, hotspot_depth: usize) -> Result<DriveAuditOutput> {
    ensure!(root.is_absolute(), "drive root must be an absolute path");
    ensure!(root.exists(), "drive root does not exist: {}", root.display());
    ensure!(hotspot_depth > 0, "hotspot depth must be greater than zero");

    let root = root
        .canonicalize()
        .with_context(|| format!("failed to canonicalize {}", root.display()))?;

    let mut total_scanned_bytes = 0_u64;
    let mut scanned_file_count = 0_u64;
    let mut warnings = Vec::new();
    let mut top_level: BTreeMap<String, Aggregate> = BTreeMap::new();
    let mut hotspots: BTreeMap<String, Aggregate> = BTreeMap::new();
    let mut candidates: BTreeMap<String, CandidateAggregate> = BTreeMap::new();
    let mut top_files = Vec::new();

    for entry in WalkDir::new(&root).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("walk error under {}: {}", root.display(), error));
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                warnings.push(format!(
                    "failed to read metadata for {}: {}",
                    entry.path().display(),
                    error
                ));
                continue;
            }
        };

        let size_bytes = metadata.len();
        total_scanned_bytes = total_scanned_bytes.saturating_add(size_bytes);
        scanned_file_count += 1;

        let parent = entry.path().parent().unwrap_or(&root);
        let parent_components = rel_components(&root, parent);

        let top_level_path = compose_path(&root, &parent_components, 1);
        add_usage(&mut top_level, top_level_path, size_bytes);

        let hotspot_path = compose_path(&root, &parent_components, hotspot_depth);
        add_usage(&mut hotspots, hotspot_path, size_bytes);

        for (candidate_path, rule) in matched_candidate_paths(&root, &parent_components) {
            let recommended_action = match rule.risk {
                Risk::Safe => RecommendedAction::DeleteCandidate,
                Risk::Caution => RecommendedAction::ReviewCandidate,
                Risk::Preserve => RecommendedAction::Preserve,
            };
            let entry = candidates
                .entry(candidate_path.clone())
                .or_insert(CandidateAggregate {
                    path: candidate_path,
                    size_bytes: 0,
                    file_count: 0,
                    category: rule.category,
                    risk: rule.risk,
                    recommended_action,
                    rationale: rule.rationale,
                    rule_id: rule.id,
                });
            entry.size_bytes = entry.size_bytes.saturating_add(size_bytes);
            entry.file_count += 1;
        }

        maybe_push_top_file(
            &mut top_files,
            LargeFileRow {
                path: entry.path().to_string_lossy().to_string(),
                size_bytes,
                extension: entry
                    .path()
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|value| value.to_lowercase()),
            },
            top_n,
        );
    }

    let mut top_level = into_usage_rows(top_level);
    top_level.truncate(top_n);

    let mut hotspots = into_usage_rows(hotspots);
    hotspots.truncate(top_n);

    top_files.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    top_files.truncate(top_n);

    let mut candidate_paths = candidates
        .into_values()
        .map(|item| DriveCandidateRow {
            path: item.path,
            size_bytes: item.size_bytes,
            file_count: item.file_count,
            category: item.category,
            risk: item.risk,
            recommended_action: item.recommended_action,
            rationale: item.rationale.to_string(),
            rule_id: item.rule_id.to_string(),
        })
        .collect::<Vec<_>>();
    candidate_paths.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    candidate_paths.truncate(top_n);

    Ok(DriveAuditOutput {
        schema_version: default_schema_version(),
        metadata: default_metadata(),
        root: root.to_string_lossy().to_string(),
        total_scanned_bytes,
        scanned_file_count,
        top_level,
        hotspots,
        top_files,
        candidate_paths,
        warnings,
    })
}

fn add_usage(map: &mut BTreeMap<String, Aggregate>, path: String, size_bytes: u64) {
    let entry = map.entry(path).or_insert(Aggregate {
        size_bytes: 0,
        file_count: 0,
    });
    entry.size_bytes = entry.size_bytes.saturating_add(size_bytes);
    entry.file_count += 1;
}

fn into_usage_rows(map: BTreeMap<String, Aggregate>) -> Vec<DriveUsageRow> {
    let mut rows = map
        .into_iter()
        .map(|(path, aggregate)| DriveUsageRow {
            path,
            size_bytes: aggregate.size_bytes,
            file_count: aggregate.file_count,
        })
        .collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    rows
}

fn rel_components(root: &Path, path: &Path) -> Vec<String> {
    path.strip_prefix(root)
        .ok()
        .into_iter()
        .flat_map(|relative| relative.components())
        .filter_map(|component| component.as_os_str().to_str().map(|value| value.to_string()))
        .collect()
}

fn compose_path(root: &Path, components: &[String], max_depth: usize) -> String {
    if components.is_empty() {
        return root.to_string_lossy().to_string();
    }

    let mut path = PathBuf::from(root);
    for component in components.iter().take(max_depth) {
        path.push(component);
    }
    path.to_string_lossy().to_string()
}

fn matched_candidate_paths(root: &Path, parent_components: &[String]) -> Vec<(String, HeuristicRule)> {
    let normalized_components = parent_components
        .iter()
        .map(|component| component.to_lowercase())
        .collect::<Vec<_>>();
    let mut matches = BTreeMap::<String, (String, HeuristicRule)>::new();

    for rule in HEURISTIC_RULES {
        if let Some(start_index) = find_subsequence(&normalized_components, rule.segments) {
            let mut candidate_path = PathBuf::from(root);
            for component in parent_components.iter().take(start_index + rule.segments.len()) {
                candidate_path.push(component);
            }
            let normalized = normalize_path(&candidate_path);
            let raw = candidate_path.to_string_lossy().to_string();
            matches
                .entry(normalized)
                .or_insert_with(|| (raw, *rule));
        }
    }

    matches
        .into_values()
        .collect()
}

fn find_subsequence(components: &[String], segments: &[&str]) -> Option<usize> {
    if segments.is_empty() || components.len() < segments.len() {
        return None;
    }

    components
        .windows(segments.len())
        .position(|window| window.iter().zip(segments.iter()).all(|(left, right)| left == right))
}

fn maybe_push_top_file(top_files: &mut Vec<LargeFileRow>, candidate: LargeFileRow, top_n: usize) {
    if top_n == 0 {
        return;
    }

    top_files.push(candidate);
    top_files.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    if top_files.len() > top_n {
        top_files.truncate(top_n);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::audit_drive;

    #[test]
    fn audit_drive_reports_top_level_and_candidates() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        let cache_dir = root.join("workspace").join("node_modules");
        let build_dir = root.join("workspace").join("target");
        let doc_dir = root.join("docs");
        fs::create_dir_all(&cache_dir).unwrap();
        fs::create_dir_all(&build_dir).unwrap();
        fs::create_dir_all(&doc_dir).unwrap();

        fs::write(cache_dir.join("lib.bin"), vec![0_u8; 128]).unwrap();
        fs::write(build_dir.join("artifact.bin"), vec![0_u8; 256]).unwrap();
        fs::write(doc_dir.join("manual.pdf"), vec![0_u8; 64]).unwrap();

        let output = audit_drive(root, 10, 2).unwrap();
        assert_eq!(output.scanned_file_count, 3);
        assert!(output.top_level.iter().any(|row| row.path.ends_with("workspace")));
        assert!(output
            .candidate_paths
            .iter()
            .any(|row| row.path.ends_with("node_modules")));
        assert!(output
            .candidate_paths
            .iter()
            .any(|row| row.path.ends_with("target")));
        assert_eq!(output.top_files[0].size_bytes, 256);
    }
}
