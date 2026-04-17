---
name: agent-hygiene
description: Use when the user asks about disk space, storage cleanup, agent artifact management, or gives vague instructions about freeing space. Provides fast Rust-powered filesystem scanning, cleanup planning, and safe execution through the `agent-hygiene` CLI.
---

# Agent Hygiene

A Rust CLI toolkit for discovering disk space usage, planning cleanup, and executing safe deletions. Designed to be called by AI agents as a fast alternative to native shell commands for filesystem analysis.

## Commands

| Command | Purpose | When to Use |
| --- | --- | --- |
| `doctor` | Validate config and check path reachability | First run, or before scan when unsure about environment |
| `scan` | Inventory known agent/tool paths from config | User mentions specific tools (Claude, VSCode, npm, etc.) |
| `processes` | Snapshot running agent processes and RAM usage | Before plan, to protect active tool assets |
| `drive` | Walk arbitrary directory trees, discover space hogs | User mentions a drive/directory, or gives vague "disk full" instructions |
| `plan` | Generate cleanup plan from scan and/or drive output | After scan or drive, to classify candidates |
| `report` | Render human-readable markdown report from scan | When user wants a readable overview |
| `clean` | Execute deletions from a plan | After user confirms the plan |

## Routing: What Does the User Want?

```
User's request
    |
    +-- Mentions specific tools/agents ------> Track A (scan pipeline)
    |
    +-- Mentions a drive or directory -------> Track B (drive pipeline)
    |
    +-- Vague: "disk full" / "clean up" -----> Quick recon first
    |       |
    |       +-- drive --root %USERPROFILE% --format summary
    |       |
    |       +-- Look at the summary:
    |           +-- Agent tools dominate -----> Track A
    |           +-- General caches dominate -> Track B
    |           +-- Mixed ------------------> Both tracks, merge into plan
    |
    +-- All tracks end the same way:
            plan -> present to user -> confirm -> clean
```

## Track A: Known Agent Paths

For targeted cleanup of agent/tool artifacts using pre-configured path lists.

```powershell
# 1. Pre-flight check (optional but recommended on first run)
agent-hygiene doctor --format summary

# 2. Inventory known paths
agent-hygiene scan --format json --output inventory.json

# 3. Snapshot running processes (recommended)
agent-hygiene processes --format json --output processes.json

# 4. Generate cleanup plan
agent-hygiene plan --inventory inventory.json --processes processes.json --format summary
agent-hygiene plan --inventory inventory.json --processes processes.json --output plan.json
```

## Track B: Disk-Wide Audit

For discovering space usage on arbitrary directories. The agent can use this autonomously when the user's instruction is vague.

```powershell
# 1. Fast discovery scan
agent-hygiene drive --root D:\ --format summary

# 2. Full audit with candidates
agent-hygiene drive --root D:\ --format json --output drive-audit.json

# 3. Feed into plan (the bridge)
agent-hygiene plan --drive-audit drive-audit.json --output plan.json
```

## Combined: Scan + Drive

When both agent-specific and general disk cleanup are needed:

```powershell
agent-hygiene plan --inventory inventory.json --drive-audit drive-audit.json --output plan.json
```

Records from both sources are merged. The same policy (retention windows, process protection) applies uniformly.

## Cleanup Execution

After generating a plan:

```powershell
# Dry run first (no actual deletions)
agent-hygiene clean --plan plan.json --dry-run --output clean-preview.json

# Execute safe candidates only
agent-hygiene clean --plan plan.json --output clean-result.json

# Include specific review candidates after user confirmation
agent-hygiene clean --plan plan.json --include-review-path "C:\path\to\confirmed" --output clean-result.json
```

## Choosing --format

| Format | Context size | Use case |
| --- | --- | --- |
| `summary` | ~1-3 KB | Agent routing decisions, quick overview for user |
| `json` | 10-200 KB | Pipeline input, detailed per-record analysis |
| `markdown` | 5-30 KB | Direct user presentation, readable tables |

**Rule of thumb**: Start with `summary` to decide next steps. Only load full `json` when you need it as pipeline input or need per-record reasoning. Use `markdown` when the output goes directly to the user.

## Interpreting Plan Output

| Field | Meaning |
| --- | --- |
| `safe_candidates` | High-confidence delete targets. `clean` handles these automatically. |
| `review_candidates` | Need user confirmation before deletion. Use `--include-review-path` to opt in. |
| `blocked` | Protected or preserve assets. Do not delete. |
| `recommended_action` | `delete_candidate` / `review_candidate` / `preserve` |
| `shell_delete_hint` | Advisory PowerShell command for deletion |
| `shell_review_hint` | Advisory PowerShell command with review reminder |

## Edge Cases

| Situation | What to do |
| --- | --- |
| All paths missing | Config may not match this machine. Run `doctor` and report to user. |
| All assets active/recent | Most items will be `blocked`. Tell user, suggest closing unused tools first. |
| `safe_candidates` is empty | No low-risk reclaimable space. Focus on presenting `review_candidates`. |
| Very large `review_candidates` | Present sorted by size. Let user cherry-pick which to include. |
| `plan --drive-audit` with no candidates | The scanned directory has no recognized patterns. Report the top-level usage from `drive --format summary` instead. |

## Rules

- Never skip user confirmation for destructive operations.
- Never assume the Rust binary has delete authority on its own.
- Prefer `summary` format for agent decision-making to minimize context usage.
- Prefer `json` format for pipeline input (plan, clean).
- Always run `plan` before `clean` — do not construct deletion commands manually.
- When the user gives a vague instruction, use `drive` for fast reconnaissance before choosing a track.

## Zero-Config Default

When the npm-installed command is used, packaged defaults are injected automatically.

- Do not pass `--config-dir` unless overriding the packaged scan config.
- Do not pass `--policy` unless overriding the packaged reclaim policy.
