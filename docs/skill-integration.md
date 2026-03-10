# Skill Integration

`agent-hygiene` is designed to be consumed by local agents and skills through its CLI.

## Recommended Flow

```powershell
agent-hygiene scan --format json --output out\inventory.json
agent-hygiene processes --format json --output out\processes.json
agent-hygiene plan --format json --inventory out\inventory.json --processes out\processes.json --output out\cleanup-plan.json
```

For fast decision-making:

```powershell
agent-hygiene plan --format summary --inventory out\inventory.json --processes out\processes.json
```

## Empty-Directory Mode

For npm-installed usage, packaged defaults are injected automatically:

```powershell
agent-hygiene doctor --format summary
agent-hygiene scan --format summary
agent-hygiene processes --format json --output processes.json
agent-hygiene plan --format summary --inventory inventory.json --processes processes.json
```

## Agent Responsibilities

- Read `safe_candidates` as high-confidence delete candidates.
- Read `review_candidates` as user-review items.
- Read `blocked` as preserve/protected items.
- Ask the user to confirm any destructive step.
- Execute removal in shell after confirmation instead of relying on the Rust binary.
