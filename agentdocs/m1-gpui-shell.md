# M1 — GPUI 壳

## 范围

- `gau-shell` 入口：`--headless` / `--stub` / `--theme` / `--data-source`
- `gau-ui::Desktop`：Toolbar 搜索 · 侧栏 · 结果虚拟表 · 状态栏 · Settings 占位
- `gau-host`：stub 语料 + 防抖 tick；Windows 上 gozd 探活占位
- `resources/theme.json`：Argus light/dark 令牌

## 跑法

```bash
cargo test --workspace
cargo run -p gau-shell -- --headless --stub
# Windows:
cargo run -p gau-shell -- --stub
```

## 验收

- headless 打印 `OK — headless smoke`
- README 含 `docs/screenshots/latest.jpg`
- CI：fmt + test（Windows runner 额外 check/clippy）
