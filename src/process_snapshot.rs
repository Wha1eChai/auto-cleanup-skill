use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessesToUpdate, System};

use crate::inventory::default_schema_version;
use crate::inventory::{Metadata, default_metadata};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessRecord {
    pub family: String,
    pub process_name: String,
    pub pid: String,
    pub working_set_bytes: u64,
    pub private_memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessGroupSummary {
    pub family: String,
    pub process_count: usize,
    pub total_working_set_bytes: u64,
    pub total_private_memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessSnapshot {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub metadata: Metadata,
    pub records: Vec<ProcessRecord>,
    pub totals_by_family: Vec<ProcessGroupSummary>,
}

pub fn capture() -> ProcessSnapshot {
    let mut system = System::new_all();
    system.refresh_processes(ProcessesToUpdate::All, true);

    let mut records = Vec::new();
    for (pid, process) in system.processes() {
        let name = process.name().to_string_lossy().to_string();
        if let Some(family) = classify_process_family(&name) {
            records.push(ProcessRecord {
                family: family.to_string(),
                process_name: name,
                pid: pid.to_string(),
                working_set_bytes: process.memory(),
                private_memory_bytes: process.virtual_memory(),
            });
        }
    }
    records.sort_by(|left, right| {
        right
            .working_set_bytes
            .cmp(&left.working_set_bytes)
            .then_with(|| left.process_name.cmp(&right.process_name))
    });

    let totals_by_family = summarize(&records);
    ProcessSnapshot {
        schema_version: default_schema_version(),
        metadata: default_metadata(),
        records,
        totals_by_family,
    }
}

fn summarize(records: &[ProcessRecord]) -> Vec<ProcessGroupSummary> {
    let mut groups: BTreeMap<String, (u64, u64, usize)> = BTreeMap::new();
    for record in records {
        let entry = groups.entry(record.family.clone()).or_insert((0, 0, 0));
        entry.0 = entry.0.saturating_add(record.working_set_bytes);
        entry.1 = entry.1.saturating_add(record.private_memory_bytes);
        entry.2 += 1;
    }

    let mut rows: Vec<_> = groups
        .into_iter()
        .map(
            |(family, (working_set, private_memory, process_count))| ProcessGroupSummary {
                family,
                process_count,
                total_working_set_bytes: working_set,
                total_private_memory_bytes: private_memory,
            },
        )
        .collect();

    rows.sort_by(|left, right| {
        right
            .total_working_set_bytes
            .cmp(&left.total_working_set_bytes)
            .then_with(|| left.family.cmp(&right.family))
    });
    rows
}

fn classify_process_family(name: &str) -> Option<&'static str> {
    let normalized = name.to_lowercase();
    if normalized == "code" {
        Some("Code")
    } else if normalized.contains("codex") {
        Some("Codex")
    } else if normalized.contains("claude") {
        Some("claude")
    } else if normalized.contains("trae") {
        Some("Trae")
    } else if normalized.contains("cursor") {
        Some("cursor")
    } else if normalized.contains("windsurf") {
        Some("windsurf")
    } else if normalized.contains("openai") {
        Some("openai")
    } else if normalized.contains("deepv") {
        Some("deepv")
    } else {
        None
    }
}
