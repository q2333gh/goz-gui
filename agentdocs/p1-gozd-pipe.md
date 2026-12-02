# P1 — gozd 管道

## 目标

把 `legacy/src/client.rs` 的帧协议迁到 `gau-host`，依赖 `goz-core`（`q2333gh/goz`）。

## 注意

- 管道名：`\\.\pipe\goz-v1`
- Hello / Query / Status / Watch 特性探测
- 失败时 `auto` → `fallback-stub`（已有）
- 勿在 UI 线程阻塞；结果进 `UiSnapshot`

## M1 现状

`pipe::probe` 仅探活；`pipe::search` 返回 Err 以强制 stub，避免半吊子解码。
