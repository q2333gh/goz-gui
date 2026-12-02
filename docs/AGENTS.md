# docs /

Delta only — screenshot & planning docs for agents.

## Scope

- Path: `docs/`
- Role: 计划、合规清单、README 截图资产与 mock 预览（非 runtime）

## Screenshot SoT

| Artifact | Path |
| --- | --- |
| README 图 | `docs/screenshots/latest.png`（JPEG 副本 `latest.jpg`） |
| 云端可拍 mock | `docs/screenshots/mock.html` |
| 历史表 | `docs/screenshot-history.md` |

任何 **UI 可见** 变更（含仅改 mock 以反映产品密度/布局）：更新上表 + README 图注，再提交。根 `AGENTS.md` 的 Hard rule 优先。

## How to capture

1. **Cloud Linux（常用）**：skill `cloud-chrome-screenshot` → `/cursor/stores/user/skills/cloud-chrome-screenshot/SKILL.md`  
   - 对含 `mock.html` 的目录起 `python3 -m http.server`，Chrome `--headless=new` 截到 `latest.png`（`timeout` + 校验文件大小）。
2. **Windows Actions**：`.github/workflows/windows-screenshot.yml`  
   - push（仅 `mock.html` / 本 workflow）：Edge/Chrome mock → `ci-windows-mock.png`（快）  
   - `workflow_dispatch`：可选 host/ui + gozd 探针（重；勿每次 push 跑）  
   - 日常 Windows clippy/test 由 `ci.yml` 承担；cursor 分支不打 release 制品。

## Pointers

- 计划：`goz-argus-ui-plan.md`
- 合规：`argus-compliance-checklist.md`
- 主题密度：`../resources/theme.json` → `resultRowHeight` 16 · `resultHeaderHeight` 18
