# auto-cleanup-skill

[![CI](https://github.com/Wha1eChai/auto-cleanup-skill/actions/workflows/ci.yml/badge.svg)](https://github.com/Wha1eChai/auto-cleanup-skill/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-blue)

[English](./README.md) | **简体中文**

面向 AI 编码代理（Claude Code、Codex 等）的高性能文件系统审计与清理规划工具，基于 Rust 实现。

以 npm 包形式分发，内部同时捆绑：

- **`acs` CLI** — Rust 原生二进制，负责扫描、规划清理方案、（可选）执行删除
- **`SKILL.md`** — 可被 Claude Code、Codex 以及任何兼容 Agent Skills 标准的工具直接加载的技能定义

`acs` 只负责发现和规划。真正的删除通过 `acs clean` 执行，它必须基于一份已由用户确认的清理计划作为输入。所有破坏性操作的用户确认由调用方 agent 负责——内置的 skill 文件详细说明了这一工作流。

## 安装

> **当前状态**：尚未正式发布到 npm registry。先从 GitHub Release 下载 tarball 安装。

### 方式一 —— 从 GitHub Release 安装（当前推荐）

```powershell
# 从以下地址下载最新的 auto-cleanup-skill-<版本号>.tgz
#   https://github.com/Wha1eChai/auto-cleanup-skill/releases
npm install -g .\auto-cleanup-skill-<版本号>.tgz
acs install-skill                       # 将 skill 注册到 Claude Code + Codex
```

### 方式二 —— 等 npm publish 上线后

```powershell
npm install -g auto-cleanup-skill
acs install-skill
```

目前仅支持 **Windows x64**。详见 [平台支持](#平台支持) 。

运行 `install-skill` 后请**重启 AI agent**，这样它才能识别新的 skill。

## 快速上手

```powershell
# 快速侦察某个盘的占用情况
acs drive --root D:\ --format summary

# 已知路径 + 磁盘审计的完整流程
acs scan --format json --output inventory.json
acs drive --root D:\ --format json --output drive-audit.json
acs plan --inventory inventory.json --drive-audit drive-audit.json --output plan.json

# 执行清理（默认只删 safe candidates）
acs clean --plan plan.json --dry-run
acs clean --plan plan.json --output result.json
```

完整的 agent 决策树和路由逻辑见 [skills/auto-cleanup-skill/SKILL.md](skills/auto-cleanup-skill/SKILL.md)（英文，agent 直接加载）。中文集成说明见 [docs/skill-integration.zh-CN.md](docs/skill-integration.zh-CN.md) 。

## 命令一览

| 命令 | 用途 |
| --- | --- |
| `doctor` | 校验打包的配置，检查各路径是否可达 |
| `scan` | 扫描已知的 agent/工具路径，产出清单 |
| `processes` | 快照正在运行的 agent 进程及其内存占用 |
| `drive` | 使用内置启发规则遍历任意目录树 |
| `plan` | 基于 `scan` 和/或 `drive` 输出，生成清理计划 |
| `report` | 把 scan 结果渲染为人类可读的 markdown 报告 |
| `clean` | 按计划执行删除（safe 自动删，review 需显式加 `--include-review-path`） |

## 输出格式

每个命令都支持：

- `--format json`：作为管道输入（plan、clean）或需要完整记录级分析时使用
- `--format summary`：约 1–3 KB 的精简 JSON，适合 agent 做路由决策
- `--format markdown`：人类可读的表格，适合直接展示给用户

**经验法则**：agent 优先用 `summary` 决定下一步，确实需要逐条分析时再加载完整 `json`，要给用户展示时用 `markdown`。

## 对接 AI agent

安装完后，用一条命令把 skill 注册给你的 agent：

```powershell
# 默认同时注册到 Claude Code 和 Codex
acs install-skill

# 只装给 Claude Code
acs install-skill --target claude

# 只装给 Codex
acs install-skill --target codex

# 装到当前项目而非用户家目录
acs install-skill --project
```

skill 文件会被复制到：

- `~/.claude/skills/auto-cleanup-skill/`（Claude Code）
- `~/.agents/skills/auto-cleanup-skill/`（Codex）

加 `--project` 则写入当前目录的 `.claude/` 和 `.agents/`。

完成后重启 agent，让它识别到新 skill。之后你跟 agent 说：

> 我的 D 盘快满了，帮我看看

它会自动调用 `acs drive` 做侦察，进入 `scan → plan → clean` 流程，并在执行删除前主动请求你确认。

## 典型场景示例

**场景 1：D 盘空间不足**

```
你：D 盘快满了，帮我清理一下
agent：[运行 acs drive --root D:\ --format summary]
       [识别出 node_modules 占 20 GB、target 占 12 GB、.pytest_cache 占 500 MB]
       [运行 acs plan --drive-audit ...]
       这是我找到的：
       - 可以安全清理（500 MB）：.pytest_cache
       - 需要确认（32 GB）：node_modules、target（caution，重建需要时间）
       要清理吗？
```

**场景 2：Claude Code 的会话历史和缓存越积越多**

```
你：我的 Claude 占了好多磁盘
agent：[运行 acs scan --format summary]
       [识别出 .claude/sessions、.claude/cache、.claude/debug 等]
       [运行 acs plan --inventory ... --processes ...]
       safe 可回收 1.2 GB（debug、cache、telemetry）
       review 可回收 3.4 GB（超过 30 天的 sessions）
       要清理吗？
```

## 开发者指南（贡献）

```powershell
# 需要 Rust 稳定版 + Node.js 18+
cargo build --release
cargo test

# 把构建好的二进制同步到 npm 包里
powershell -ExecutionPolicy Bypass -File .\scripts\sync-npm-binary.ps1

# 打一个本地 tarball，可以直接发给朋友
npm --prefix .\packages\npm-cli pack
# → packages/npm-cli/auto-cleanup-skill-*.tgz
```

## 目录结构

```text
src/                          # Rust CLI 源码
config/                       # 打包的扫描规则 + 回收策略
skills/auto-cleanup-skill/    # Agent skill 定义（Claude Code / Codex 共享）
packages/npm-cli/             # npm 包装层（捆绑二进制 + 配置 + skill）
scripts/                      # 构建和同步脚本
tests/                        # Rust 集成测试
fixtures/                     # 确定性样本输入（用于测试）
```

## 平台支持

| 平台 | 状态 |
| --- | --- |
| Windows x64 | 已支持 |
| Linux x64 / arm64 | 暂未支持——路径规则和配置文件都是 Windows 专属，已列入后续工作 |
| macOS | 暂未支持 |

Rust 核心代码大部分是可跨平台的；当前的阻塞项：

- `path_rules::normalize_path` 强制把路径分隔符替换成反斜杠
- 环境变量展开只认 `%VAR%` 格式（不认 `$VAR` / `$HOME`）
- `config/*.json` 里的路径与正则都是 Windows 形态

欢迎提 PR 解决这些问题。

## 参与贡献

问题反馈、bug 报告、PR 欢迎提交到 [github.com/Wha1eChai/auto-cleanup-skill/issues](https://github.com/Wha1eChai/auto-cleanup-skill/issues) 。

## 许可证

[MIT](./LICENSE)
