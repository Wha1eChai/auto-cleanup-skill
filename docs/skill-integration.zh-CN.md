# Skill 集成指南

[English](./skill-integration.md) | **简体中文**

`auto-cleanup-skill` 捆绑的 `acs` Rust CLI 专为 AI agent 设计——用于高速文件系统分析、清理规划和安全执行。

## 两条输入通道

### 通道 A：已知路径（scan 流程）

扫描预配置的 agent / 工具产物路径。

```powershell
acs doctor --format summary
acs scan --format json --output inventory.json
acs processes --format json --output processes.json
acs plan --inventory inventory.json --processes processes.json --output plan.json
```

### 通道 B：磁盘审计（drive 流程）

遍历任意目录以发现占用大户。

```powershell
acs drive --root D:\ --format json --output drive-audit.json
acs plan --drive-audit drive-audit.json --output plan.json
```

### 合并

两路数据一起送进 `plan`：

```powershell
acs plan --inventory inventory.json --drive-audit drive-audit.json --output plan.json
```

两个来源的记录会被合并，同一套 policy（retention window、process protection）统一生效。

## 快速决策

用 `--format summary` 获取轻量输出，适合 agent 路由决策：

```powershell
acs drive --root %USERPROFILE% --format summary
acs plan --drive-audit drive-audit.json --format summary
```

## 执行清理

```powershell
acs clean --plan plan.json --dry-run --output preview.json
acs clean --plan plan.json --output result.json
acs clean --plan plan.json --include-review-path "C:\已确认\路径" --output result.json
```

## Agent 的职责

- 把 `safe_candidates` 当作高置信度的删除候选
- 把 `review_candidates` 当作需要用户确认的项目
- 把 `blocked` 当作受保护 / 不可删的项目
- 路由决策用 `--format summary`；管道输入用 `--format json`
- 执行 `clean` 前必须请用户确认
- 用户指令模糊时，先用 `drive --format summary` 快速侦察

## 零配置默认

npm 安装后包内的配置会自动注入，无需手动指定：

- 除非想覆盖打包的扫描配置，否则不用传 `--config-dir`
- 除非想覆盖打包的回收策略，否则不用传 `--policy`
