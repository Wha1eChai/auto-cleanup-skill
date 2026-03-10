---
name: agent-hygiene
description: Use when analyzing local coding-agent assets, producing cleanup plans, or preparing safe/review cleanup checklists from the `agent-hygiene` CLI outputs. Best for workflows that scan local agent data, estimate reclaimable space, separate safe vs review candidates, and only execute deletion externally after explicit user confirmation.
---

# Agent Hygiene

Use this skill when the task is to inspect local coding-agent artifacts and turn them into a user-confirmed cleanup workflow.

## Workflow

1. Run `agent-hygiene scan --format json`.
2. Optionally run `agent-hygiene processes --format json` when current activity matters.
3. Run `agent-hygiene plan --format summary` for a quick decision surface.
4. Run `agent-hygiene plan --format json` when you need full per-record reasoning.
5. Split results into:
   - `safe_candidates`
   - `review_candidates`
   - `blocked`
6. Present:
   - a safe delete list
   - a review-required list
   - protected/current assets that are intentionally excluded
7. Only after user confirmation, execute deletion externally through shell commands.

## Command Sequence

```powershell
agent-hygiene scan --format json --output out\inventory.json
agent-hygiene processes --format json --output out\processes.json
agent-hygiene plan --format summary --inventory out\inventory.json --processes out\processes.json
agent-hygiene plan --format json --inventory out\inventory.json --processes out\processes.json --output out\cleanup-plan.json
```

## Zero-Config Default

When the npm-installed command is used, packaged defaults are injected automatically.

- Do not pass `--config-dir` unless you want to override the packaged scan config.
- Do not pass `--policy` unless you want to override the packaged reclaim policy.

## What To Trust

- Trust `safe_candidates` as high-confidence delete candidates.
- Trust `review_candidates` as items that need user confirmation.
- Trust `blocked` as preserve/protected items.
- Trust `recommended_action` as the default action label.
- Use `shell_delete_hint` and `shell_review_hint` only as advisory commands.

## Rules

- Never assume the Rust binary has delete authority.
- Never skip user confirmation for destructive shell commands.
- Prefer `plan --format summary` for agent routing and fast summaries.
- Prefer `plan --format json` for detailed reasoning or audit trails.
