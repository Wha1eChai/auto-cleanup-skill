# Skill Integration

**English** | [简体中文](./skill-integration.zh-CN.md)

`auto-cleanup-skill` ships the `acs` Rust CLI designed to be consumed by AI agents for fast filesystem analysis, cleanup planning, and safe execution.

## Two Input Tracks

### Track A: Known Paths (scan pipeline)

Pre-configured paths for agent/tool artifacts.

```powershell
acs doctor --format summary
acs scan --format json --output inventory.json
acs processes --format json --output processes.json
acs plan --inventory inventory.json --processes processes.json --output plan.json
```

### Track B: Disk Audit (drive pipeline)

Walk arbitrary directories to discover space hogs.

```powershell
acs drive --root D:\ --format json --output drive-audit.json
acs plan --drive-audit drive-audit.json --output plan.json
```

### Combined

```powershell
acs plan --inventory inventory.json --drive-audit drive-audit.json --output plan.json
```

## Fast Decision-Making

Use `--format summary` for lightweight output suitable for agent routing:

```powershell
acs drive --root %USERPROFILE% --format summary
acs plan --drive-audit drive-audit.json --format summary
```

## Cleanup Execution

```powershell
acs clean --plan plan.json --dry-run --output preview.json
acs clean --plan plan.json --output result.json
acs clean --plan plan.json --include-review-path "C:\confirmed\path" --output result.json
```

## Agent Responsibilities

- Read `safe_candidates` as high-confidence delete candidates.
- Read `review_candidates` as user-review items.
- Read `blocked` as preserve/protected items.
- Use `--format summary` for routing decisions; `--format json` for pipeline input.
- Ask the user to confirm any destructive step before running `clean`.
- When the user's request is vague, use `drive --format summary` for quick reconnaissance.

## Zero-Config Default

For npm-installed usage, packaged defaults are injected automatically:

- Do not pass `--config-dir` unless overriding the packaged scan config.
- Do not pass `--policy` unless overriding the packaged reclaim policy.
