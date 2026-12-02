# goz-gui · Argus UI

**Windows** 上以 **Argus（GPUI）** 为 UI 真源，重写 [goz](https://github.com/q2333gh/goz) 的桌面搜索前端。

本仓是 [`mustafaahci/goz-gui`](https://github.com/mustafaahci/goz-gui) 的 fork：上游 Win32 / Everything 1.5 风格实现归档在 [`legacy/`](legacy/)，**不再作为 UI 真源**。

| | |
|--|--|
| 远程 | https://github.com/q2333gh/goz-gui |
| 引擎 | https://github.com/q2333gh/goz |
| UI 参考 | [Argus](https://github.com/q2333gh/Argus) · [clash-verge-argus-ui](https://github.com/q2333gh/clash-verge-argus-ui) |

## 截图（M1）

![goz-gui Argus light · M1 stub](docs/screenshots/latest.png)

> M1：Argus light 令牌 · 搜索 Toolbar · 侧栏 · 虚拟结果表 · stub 数据源。真 gozd 管道见 P1。

## 已锁定

| ID | 决定 |
|----|------|
| **平台** | Windows only（GPUI 窗）；`--headless` 可在任意 OS 冒烟 |
| **主题** | Argus `theme.json`；**默认 light** |
| **分层** | `gau-host` → `gau-ui`（theme / regions / tables）→ `gau-shell` |
| **旧 UI** | `legacy/` 只读参考 |

## 快速开始

```bash
cargo test --workspace
cargo run -p gau-shell -- --headless --stub
```

Windows 开窗：

```powershell
cargo run -p gau-shell -- --stub
# 或接 gozd（P1 完整接线前仍可能 fallback-stub）
cargo run -p gau-shell -- --data-source auto
```

## 仓库布局

```
crates/gau-shell   # bin: goz-gui
crates/gau-host    # UiSnapshot / stub|gozd / tick
crates/gau-ui      # Desktop / theme / regions / tables / nav
resources/         # Argus theme.json + icons
legacy/            # 上游 Win32 GUI 归档
docs/              # 计划 + screenshots
agentdocs/         # 里程碑说明
```

## 文档

- [可执行计划](docs/goz-argus-ui-plan.md)
- [Agent 入口](AGENTS.md)
- [M1 壳](agentdocs/m1-gpui-shell.md)

## 状态

**M1 GPUI 壳** 已合入分支：`cursor/argus-rewrite-e967`。P1 起接线 gozd 帧协议并继续 Everything 功能 parity。
