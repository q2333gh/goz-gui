# P1 — gozd 管道

## 目标

把 `legacy/src/client.rs` 的帧协议迁到 `gau-host`，依赖 `goz-core`（`q2333gh/goz`）。

## 注意

- 管道名：`\\.\pipe\goz-v1`
- Hello / Query / Status / Watch 特性探测
- 失败时 `auto` → `fallback-stub`（已有）
- 勿在 UI 线程阻塞；结果进 `UiSnapshot`

## 状态（已接线）

- `goz-core` 已作为 workspace 依赖接入（git `q2333gh/goz` · `main`）。
- `crates/gau-host/src/pipe.rs`：
  - Windows：打开管道 → `Hello` → `Query`（`want_size` / `want_mtime`）→ 收集 `Results` 直到 `!more`（页数上限 `MAX_RESULT_PAGES`）。
  - `ResultItem` → `ResultRow { name, path, size, modified_ms, is_dir }`。
  - `probe()` 做 Hello 探活；失败仍走 stub。
  - 非 Windows：仅 stub；映射 / 编码辅助函数可单测。
- 单元测试覆盖编码帧、映射与分页折叠（无需 live pipe）。

## 仍缺（后续）

- `goz-winfs` 管道 owner 信任校验（legacy `pipe_server_is_trusted`）
- overlapped I/O + 取消 / stale 搜索（legacy worker 线程）
- Status / Watch / features 探测与布尔语法 probe
- 虚拟表按块 `offset`/`limit`（当前一次拉齐，硬顶 `MAX_QUERY_ROWS`）
