# goz-gui · Argus UI

**Windows** 上以 **Argus（GPUI）** 为 UI 真源，重写 [goz](https://github.com/q2333gh/goz) 的桌面搜索前端。

本仓是 [`mustafaahci/goz-gui`](https://github.com/mustafaahci/goz-gui) 的 fork：上游 Win32 / Everything 1.5 风格实现归档在 [`legacy/`](legacy/)，**不再作为 UI 真源**。

| | |
|--|--|
| 远程 | https://github.com/q2333gh/goz-gui |
| 引擎 | https://github.com/q2333gh/goz |
| UI 参考 | [Argus](https://github.com/q2333gh/Argus) · [clash-verge-argus-ui](https://github.com/q2333gh/clash-verge-argus-ui) |

## 截图

![goz-gui Argus light · 云端截图](docs/screenshots/latest.png)

> 云端 Chrome 实拍（`docs/screenshots/mock.html`）：Argus light · **Everything 式紧密行（15px，`listview_item_high≈15`）** · 11px 行字 · 搜索框 · 侧栏 · 虚拟表 + 滚动条 · Preview · tip。Windows mock 截图 + `gau-host`/`gau-ui`/`gozd` 探针见 Actions `windows-screenshot`（push 或 `workflow_dispatch`）。

## 已锁定

| ID | 决定 |
|----|------|
| **平台** | Windows only（GPUI 窗）；`--headless` 可在任意 OS 冒烟 |
| **主题** | Argus `theme.json`；**默认 light** |
| **分层** | `gau-host` → `gau-ui`（theme / regions / tables / pages）→ `gau-shell` |
| **旧 UI** | `legacy/` 只读参考 |
| **管道** | goz-core `encode_request` / `FrameDecoder`（P1 已接线） |

## 快速开始

```bash
cargo test --workspace
cargo run -p gau-shell -- --headless --stub
```

Windows 开窗：

```powershell
cargo run -p gau-shell -- --stub
# 接 gozd（需本机 gozd 监听 \\.\pipe\goz-v1）
cargo run -p gau-shell -- --data-source auto
```

## 仓库布局

```
crates/gau-shell   # bin: goz-gui
crates/gau-host    # UiSnapshot / stub|gozd pipe / tick / hotkey
crates/gau-ui      # Desktop / theme / regions / tables / pages / a11y
resources/         # Argus theme.json + motion.json + icons
locales/           # zh-CN / en
legacy/            # 上游 Win32 GUI 归档
docs/              # 计划 + 合规清单 + screenshots
```

## 文档

- [可执行计划](docs/goz-argus-ui-plan.md)
- [Argus 合规清单](docs/argus-compliance-checklist.md)
- [Agent 入口](AGENTS.md)

## 状态

Argus 公开 `gpui` 范围内应完成项已合入分支 `cursor/argus-rewrite-e967`。可选：vendored `gpui-pre`、Windows NotifyIcon / RegisterHotKey 实挂、真机窗截图。
