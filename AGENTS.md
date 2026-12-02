# goz-gui · Argus / GPUI

## Overview

- Windows 桌面搜索前端：用 **Argus / GPUI** 重写 [goz](https://github.com/q2333gh/goz) GUI（fork of mustafaahci/goz-gui）。
- Workspace crates：`gau-shell`（bin `goz-gui`）→ `gau-ui` → `gau-host`；`legacy/` 为归档 Win32 UI，**排除出 workspace**。
- GPUI 窗口 **仅 Windows**；任意 OS 可用 `--headless --stub` 冒烟。

## Map

编辑某区域前先读对应文件：

| Area | Read first |
| --- | --- |
| UI（theme / regions / tables / Desktop） | `crates/gau-ui/AGENTS.md` |
| 宿主 / gozd pipe / stub | `crates/gau-host/src/pipe.rs` · `agentdocs/p1-gozd-pipe.md` |
| Shell 入口 / CLI | `crates/gau-shell/src/main.rs` · `agentdocs/m1-gpui-shell.md` |
| 计划 / 合规 | `docs/goz-argus-ui-plan.md` · `docs/argus-compliance-checklist.md` |
| 截图 / README 图 | `docs/AGENTS.md` |
| Argus 映射笔记 | `agentdocs/argus-ui-map.md` |

## Commands

- Fmt check：`cargo fmt --all -- --check`
- 测 host/ui：`cargo test -p gau-host --all-targets` · `cargo test -p gau-ui --all-targets`
- 全 workspace（Windows CI）：`cargo test --workspace --all-targets`
- Headless 冒烟（任意 OS）：`cargo run -p gau-shell -- --headless --stub`
- Windows 开窗：`cargo run -p gau-shell -- --stub`（接 gozd：`--data-source auto`）
- 便捷脚本：`scripts/check.sh`（fmt + host tests + best-effort headless）

CI：`.github/workflows/ci.yml`（Linux headless + Windows clippy/test/build）。

## Boundaries

- **Hard rule — UI 可见变更必须更新 README 截图**：凡改动会反映到界面（布局、密度、主题 token、regions、表行、caption、mock 等），必须同步更新：
  1. `docs/screenshots/latest.png`（及需要时的 `.jpg`）
  2. README 中引用该图的说明（`![…](docs/screenshots/latest.png)` 段落）
  3. 若 mock 是 SoT 预览：同步 `docs/screenshots/mock.html`，并在 `docs/screenshot-history.md` 留一行说明
  - 云端 Linux 实拍：用户 store skill **`cloud-chrome-screenshot`** → `/cursor/stores/user/skills/cloud-chrome-screenshot/SKILL.md`（对 `docs/screenshots/mock.html` 起本地 HTTP + Chrome headless）
  - Windows runner 真机/ mock 截图：`.github/workflows/windows-screenshot.yml`（`workflow_dispatch` / `cursor/**` 路径触发）
- 勿编辑 `legacy/` 作为功能真源；只读对照。勿改 `target/`、生成物。
- 勿提交密钥 / 真实 `.env`。
- 不整仓抄 Argus / 不默认 vendor `gpui-pre`；搬 theme · regions · tables · Desktop 分层与 UX（见计划文档）。
- 结果表密度：`resources/theme.json` → `resultRowHeight` **12**（Everything 式紧密行）；改密度须连带 mock + README 截图。
- 改其他 crate 前先读该路径的 nested `AGENTS.md`（若有）。

## Deeper context

- 可执行计划：`docs/goz-argus-ui-plan.md`
- 合规清单：`docs/argus-compliance-checklist.md`
- 截图流程：`docs/AGENTS.md` · skill `cloud-chrome-screenshot`
- gozd 帧协议：`gau-host::pipe` + goz-core `encode_request` / `FrameDecoder`
- 主题 / motion / icons：`resources/`
- 文案：`locales/zh-CN.json` · `locales/en.json`
