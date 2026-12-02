//! Windows GPUI 壳入口（Argus UI）。
//!
//! 默认拉起 Argus 风格 GPUI 窗口；`--headless` 仅冒烟打印后退出。
//!
//! 配置优先级：CLI → env(`GAU_*`) → settings.json → 默认。

use gau_host::{settings_path, Host, HostConfig};
use gau_ui::{run_gpui_app, run_headless_smoke};

fn main() {
    let raw: Vec<String> = std::env::args().collect();
    let headless = raw.iter().any(|a| a == "--headless");
    let cfg = HostConfig::resolve(Some(&raw));
    let host = Host::with_config(cfg);
    let snap = host.snapshot();
    let hc = host.config();

    if headless {
        let report = run_headless_smoke(&host, 4);
        println!("goz-gui Argus UI headless");
        println!(
            "  configured={} active={} theme={}",
            snap.configured_source.as_str(),
            snap.active_source.as_str(),
            hc.theme
        );
        println!(
            "  layers source={} theme={}",
            hc.layer_source.as_str(),
            hc.layer_theme.as_str()
        );
        println!("  settings={}", settings_path().display());
        println!("  detail={}", snap.source_detail);
        println!("  {report}");
        println!("OK — headless smoke");
        return;
    }

    if !cfg!(windows) {
        eprintln!("goz-gui GPUI 窗口仅支持 Windows（对齐 Argus / CVAU）。");
        eprintln!("Linux/macOS 请用: cargo run -p gau-shell -- --headless --stub");
        std::process::exit(1);
    }

    println!("goz-gui Argus UI — starting GPUI window…");
    println!(
        "  data-source={} · theme={} · {}",
        snap.configured_source.as_str(),
        hc.theme,
        snap.source_detail
    );
    println!("  settings.json → {}", settings_path().display());
    run_gpui_app(host);
}
