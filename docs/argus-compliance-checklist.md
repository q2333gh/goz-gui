# Argus UI/UX 合规清单（活文档）

目标：全部应完成项非 ❌ 才视为「遵守 Argus 全部 UI/UX」的完成态（在公开 `gpui` 可实现范围内；vendored `gpui-pre` 标为可选增强）。

图例：✅ 完成 · 🟡 部分 · ❌ 未做 · ⏸ 产品不适用 / 可选

| ID | 项 | 状态 | 备注 |
|----|----|------|------|
| T1 | `theme.json` 令牌 + 默认 light | ✅ | 线程本地 Palette 缓存 |
| T2 | 字体 Segoe/雅黑 · 13px · 1.4 · tnum | ✅ | view 强制 `tnum` + line-height |
| T3 | control r4 / card r6 / flyout r8 · control_edge | ✅ | `radius::*` + control_edge |
| R1 | Desktop 单根状态 | ✅ | `AppState` / `Desktop` |
| R2 | RegionLedger 按因失效 | ✅ | `RegionCache` soft-arch tick |
| R3 | Region **cache/replay** | ✅ | generation / should_replay / mark_replayed |
| TB1 | 虚拟行窗口 | ✅ | `RowWindow` |
| TB2 | 自绘 TableBody + CellValues | ✅ | 逻辑 + Windows view 行渲染 |
| TB3 | 列拖宽 / WidthGlide / flip | ✅ | `resize_column` + WidthGlide；Ctrl+[ ] 调宽 |
| TB4 | isolate_glides 滚动隔离 | ✅ | `ScrollIsolate` + wheel 门闩 |
| TB5 | 自定义滚动条 | ✅ | `ScrollbarMetrics` + view 拇指 |
| IN1 | 真 Input（非点按切 stub） | ✅ | `SearchInput` + `on_key_down` 灌入 |
| IN2 | locales 文案 | ✅ | `locales/zh-CN.json` · `en.json` |
| IN3 | Lucide product_icons | 🟡 | SVG 资源；非完整 Lucide 集 |
| W1 | caption 标题栏语义 | ✅ | `CaptionLayout` + view caption |
| W2 | Mica / opaque 回退 | ✅ | `WindowChrome`；Settings 可切换 |
| W3 | DPI / content zoom / compact | ✅ | zoom clamp · compact_level |
| M1 | motion.json | ✅ | t-med / t-slow / widthGlide |
| M2 | 页切/对话框 presence | ✅ | `presence` · `DialogHost.presence` |
| M3 | tip 250ms / 500ms | ✅ | `TipController` |
| F1 | 菜单浮层关投影 | ✅ | `FlyoutStyle.drop_shadow = false` |
| F2 | dialogs | ✅ | About / Confirm 宿主 |
| P1 | 托盘 | 🟡 | `TrayState` + 标题栏关/最小化已接 GPUI；NotifyIcon 待 OS |
| P2 | 全局热键 | 🟡 | `HotkeyConfig` + Settings；RegisterHotKey 待 OS 挂接 |
| P3 | a11y 文字上报 | ✅ | `A11yAnnouncer` |
| D1 | gozd 真管道 | ✅ | `gau-host::pipe` + goz-core 帧协议 |
| D2 | Folders/Filters/Bookmarks/Preview | ✅ | CSV + 左侧停靠（与结果表并存）+ Preview |
| D3 | Settings 完整 | ✅ | theme/locale/source/hotkey/backdrop |
| D4 | 菜单栏 / Match Case·Path / 筛选栏 / 历史 | ✅ | 横向 filter chips + menu/toolbar + history flyout |
| D5 | Date Modified / Type 列 + 结果右键菜单 | ✅ | Open=关联启动；Open Path=explorer /select |
| D7 | Find in results（Ctrl+F / F3） | ✅ | `FindBar` + `find_in_names` |
| D8 | 搜索历史下拉 + Thumbnails 网格 | ✅ | flyout `history` · `render_thumbnails` |
| D6 | 状态栏指示器 + Details/Thumbs | ✅ | Case/Path/Filter + 选中尺寸/日期 |
| V1 | Windows 实机截图进 README | 🟡 | README 已挂云端 Chrome 实拍 mock；真 Win GPUI 窗待本机替换 |
| X1 | vendored gpui-pre / gpui-kit 0.10 | ⏸ | 可选；与 CVAU 同策略暂用公开 gpui 0.2.2 |
| X2 | ChartLayer / tiny-skia | ⏸ | 搜索产品无实时曲线主路径 |

更新规则：每合入一块就改本表；全部应完成项非 ❌ 才停。
