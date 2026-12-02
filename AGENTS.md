# Agent 入口

1. 本仓是 **mustafaahci/goz-gui** 的 fork，UI SoT 已改为 **Argus / GPUI 分层**（`gau-shell` / `gau-host` / `gau-ui`）。  
2. 上游 Win32 Everything 风格实现归档在 [`legacy/`](legacy/)（默认不编入 workspace）。  
3. 引擎 fork：[`q2333gh/goz`](https://github.com/q2333gh/goz)。  
4. 决策与阶段：[`docs/goz-argus-ui-plan.md`](docs/goz-argus-ui-plan.md)。  
5. 改代码后：`cargo fmt && cargo test --workspace`；Windows 上再 `cargo run -p gau-shell`。  
6. 不整仓抄 Argus；搬 **theme / regions / tables / Desktop** 分层与 UX，对齐 [`clash-verge-argus-ui`](https://github.com/q2333gh/clash-verge-argus-ui)。

索引：[`agentdocs/README.md`](agentdocs/README.md)。
