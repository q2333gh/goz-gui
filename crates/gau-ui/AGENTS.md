# gau-ui

Delta only — do **not** repeat root `AGENTS.md` defaults.

## Scope

- Path: `crates/gau-ui`
- Role: Argus 风格 Desktop — theme · regions · virtual tables · pages · a11y / caption / tips；Windows 上挂 GPUI `view`
- Depends on: `gau-host`（`UiSnapshot` / tick）；主题真源 `resources/theme.json`

## Stack (local)

- 逻辑层（任意 OS）：`state` · `theme` · `regions` · `tables` · `input_buf` · `pages/*`
- GPUI 渲染：`#[cfg(windows)]` — `view` · `assets`；非 Windows 的 `run_gpui_app` 会 panic（用 headless）

## Commands (from repo root)

- Test：`cargo test -p gau-ui --all-targets`
- 经 shell 冒烟：`cargo run -p gau-shell -- --headless --stub`

## Local conventions

- Token 化：颜色 / 尺寸走 `theme` + `resources/theme.json`，避免散落硬编码。
- 结果行高：`resultRowHeight` = **16**（`theme::dimension_f32`）；单测约束约 14–18。
- 虚拟表：`tables.rs`（`VirtualTableState` / `RowWindow`）；滚动条几何在 `scrollbar.rs`。
- Regions：按代失效 / replay（`regions.rs`），对齐 Argus 习惯。
- 可见 UI 变更 → 必须更新 mock + README 截图（见根 AGENTS **Hard rule**）。

## Traps

- 在 Linux CI 只能测逻辑 + headless；真窗 / Mica / 托盘 OS 挂接需 Windows。
- 改 `theme.json` 维度后同步 `docs/screenshots/mock.html` CSS（行高、侧栏等），再截 `latest.png`。

## Pointers

- 分层图：`docs/goz-argus-ui-plan.md`
- Argus 映射：`agentdocs/argus-ui-map.md`
- 合规：`docs/argus-compliance-checklist.md`
