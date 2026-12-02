# Argus UI/UX 合规清单（活文档）

目标：全部 ✅ 才视为「遵守 Argus 全部 UI/UX」的完成态（在公开 `gpui` 可实现范围内；vendored `gpui-pre` 标为可选增强）。

图例：✅ 完成 · 🟡 部分 · ❌ 未做 · ⏸ 产品不适用（搜索器无曲线页）

| ID | 项 | 状态 | 备注 |
|----|----|------|------|
| T1 | `theme.json` 令牌 + 默认 light | 🟡 | 已镜像；缺线程本地 Palette 缓存 |
| T2 | 字体 Segoe/雅黑 · 13px · 1.4 · tnum | 🟡 | 令牌有；渲染层未强制 tnum |
| T3 | control r4 / card r6 / flyout r8 · control_edge | 🟡 | 常量+edge 有 |
| R1 | Desktop 单根状态 | 🟡 | AppState；需持续对齐 |
| R2 | RegionLedger 按因失效 | 🟡 | 有计数；缺真缓存 |
| R3 | Region **cache/replay** | ❌ | 进行中 |
| TB1 | 虚拟行窗口 | 🟡 | RowWindow 有 |
| TB2 | 自绘 TableBody + CellValues | ❌ | 进行中 |
| TB3 | 列拖宽 / WidthGlide / flip | ❌ | 进行中 |
| TB4 | isolate_glides 滚动隔离 | ❌ | 进行中 |
| TB5 | 自定义滚动条 | ❌ | |
| IN1 | 真 Input（非点按切 stub） | ❌ | gpui 0.2 无 kit Input；需自研 |
| IN2 | locales 文案 | ❌ | 进行中 |
| IN3 | Lucide product_icons | 🟡 | 临时 SVG |
| W1 | caption 标题栏语义 | 🟡 | 逻辑模块已加 |
| W2 | Mica / opaque 回退 | 🟡 | 逻辑模块已加；Win 实装待接 |
| W3 | DPI / content zoom / compact | 🟡 | zoom/compact 逻辑有 |
| M1 | motion.json | 🟡 | 已复制 Argus 文件 |
| M2 | 页切/对话框 presence | ❌ | |
| M3 | tip 250ms / 500ms | ❌ | |
| F1 | 菜单浮层关投影 | ❌ | |
| F2 | dialogs | ❌ | |
| P1 | 托盘 | 🟡 | 状态机有；Win 挂接待 |
| P2 | 全局热键 | 🟡 | 配置有；注册待 |
| P3 | a11y 文字上报 | ❌ | |
| D1 | gozd 真管道 | ❌ | 子代理进行中 |
| D2 | Folders/Filters/Bookmarks/Preview | ❌ | 子代理进行中 |
| D3 | Settings 完整 | 🟡 | |
| V1 | Windows 实机截图进 README | ❌ | 现为 HTML mock |
| X1 | vendored gpui-pre / gpui-kit 0.10 | ❌ | 可选；CVAU 同策略暂用公开 gpui |
| X2 | ChartLayer / tiny-skia | ⏸ | 搜索产品无实时曲线主路径 |

更新规则：每合入一块就改本表；全部应完成项非 ❌ 才停。
