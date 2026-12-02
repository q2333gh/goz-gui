//! GPUI UI：theme / regions / tables / state；Windows 上再挂 Desktop 窗口。
//! 真源参考 Argus `src-gpui/`（不整仓 vendoring）与 clash-verge-argus-ui 分层。

pub mod a11y;
pub mod caption;
pub mod chrome;
pub mod dialogs;
pub mod flyout;
pub mod i18n;
pub mod input_buf;
pub mod motion;
pub mod nav;
pub mod pages;
pub mod presence;
pub mod regions;
pub mod scrollbar;
pub mod state;
pub mod tables;
pub mod theme;
pub mod tips;
pub mod tray;
pub mod window_chrome;

#[cfg(windows)]
pub mod assets;
#[cfg(windows)]
mod view;

pub use state::{run_headless_smoke, AppState};

#[cfg(windows)]
pub use view::run_gpui_app;

/// 非 Windows：占位，避免 shell 条件编译过重。
#[cfg(not(windows))]
pub fn run_gpui_app(_host: gau_host::Host) {
    panic!("GPUI window is Windows-only; use --headless");
}
