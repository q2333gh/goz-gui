# Argus → goz-gui 映射

| Argus | goz-gui Argus 化 |
|-------|------------------|
| `Desktop` | `gau_ui::Desktop` |
| `regions` / notify_snapshot | `regions::RegionLedger` + `TickOutcome` |
| `theme.json` / Palette | `resources/theme.json` + `theme::Palette` |
| 虚拟表 / TableBody | `tables::VirtualTableState` + 结果行 |
| Vitals 概况带 | 状态栏 match count（搜索产品更轻） |
| 侧栏 section_rail | Search / Folders / Filters / Bookmarks / Settings |
| 标题栏搜索 | Toolbar 主导搜索框（Everything 习性 + Argus 控件面） |

详细 Argus 体系见 clash-verge-argus-ui 的 `agentdocs/argus-ui-system.md`。
