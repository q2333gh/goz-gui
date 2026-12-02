# goz-gui × Argus UI — 可执行计划

## 目标

用 **Argus 的 GUI 风格、完整 UI/UX 习惯、以及分层 libs**（theme token · regions 按因失效 · 虚拟表 · Desktop 单根状态）重写 goz-gui。

| | |
|--|--|
| 产品 | Everything 式即时文件搜索（goz / gozd） |
| UI SoT | GPUI + Argus 令牌（`resources/theme.json`） |
| 平台 | **Windows only**（窗口）；headless 冒烟可在任意 OS |
| 引擎 | fork [`q2333gh/goz`](https://github.com/q2333gh/goz) |
| 旧 UI | `legacy/` 归档，不作真源 |

## 已锁定

| ID | 决定 |
|----|------|
| **D1** | fork `mustafaahci/goz` + `mustafaahci/goz-gui` → `q2333gh/*` |
| **D2** | Windows GPUI；否决继续 Win32 自绘为主路径 |
| **D3** | 默认 **light** Argus theme；废弃散落硬编码色 |
| **D4** | 分层：`gau-host`（快照）→ `gau-ui`（regions/tables）→ `gau-shell` |
| **D5** | 不 vendoring Argus `gpui-pre`（与 CVAU 一致；后续可评估） |

## 阶段

| 里程碑 | 内容 | 状态 |
|--------|------|------|
| **M1** | GPUI 壳 · 搜索框 · 侧栏 · 虚拟结果表 · stub 数据 · headless · 截图进 README | ✅ |
| **P1** | gozd 命名管道帧协议（`gau-host::pipe` + goz-core）· auto fallback | ✅ |
| **P2** | 真 Input · locales · Settings 全量 · caption/Mica/motion/tips/dialogs | ✅ |
| **P3** | Folders / Filters / Bookmarks / Preview parity | ✅ |
| **P4** | 托盘 · 全局热键（语义 ✅；Win NotifyIcon / RegisterHotKey OS 挂接 🟡） | 🟡 |

合规细项见 [argus-compliance-checklist.md](argus-compliance-checklist.md)。

## 分层 libs（「核心酷层层」）

```
gau-host          UiSnapshot / Host::tick / stub|gozd pipe / hotkey
    │
gau-ui
  theme.rs        Argus Palette / dimension / radius / control · TLS 缓存
  regions.rs      RegionCache generation / replay
  tables.rs       VirtualTableState / RowWindow / CellValues / WidthGlide
  scrollbar.rs    自绘滚动条几何
  input_buf.rs    SearchInput
  pages/*         Folders/Filters/Bookmarks/Settings/Preview
  a11y/flyout/dialogs/presence/tips/tray/caption/window_chrome
  Desktop         单根状态 + Windows view 分区渲染
    │
gau-shell         bin goz-gui
```

## 参考

- Argus：`q2333gh/Argus` · `agentdocs` in clash-verge-argus-ui  
- 上游功能清单：`docs-legacy/README.upstream.md` · `legacy/`
