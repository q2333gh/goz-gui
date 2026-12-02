//! 标题栏 / caption 语义（对齐 Argus `caption.rs`）。
//!
//! 窗口绘制在 Windows `view` 层消费这些常量；逻辑与偏好在此，便于无窗测试。

/// 标题栏高度（逻辑 px；Argus 极简标题栏）。
pub const TITLEBAR_HEIGHT: f32 = 32.;

/// 搜索框目标宽度上限（Argus layout.searchWidth）。
pub const SEARCH_WIDTH_MAX: f32 = 480.;

/// 标题栏按钮命中区。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionButton {
    Minimize,
    Maximize,
    Close,
}

impl CaptionButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Close => "close",
        }
    }
}

/// 标题栏布局：品牌 + 可拖动空白 + 系统按钮。
#[derive(Debug, Clone)]
pub struct CaptionLayout {
    pub brand: String,
    pub title: String,
    pub always_on_top: bool,
    pub maximized: bool,
}

impl Default for CaptionLayout {
    fn default() -> Self {
        Self {
            brand: "goz".into(),
            title: "goz · Argus UI".into(),
            always_on_top: false,
            maximized: false,
        }
    }
}

impl CaptionLayout {
    /// 搜索框宽度：约占客户区 30%，封顶 SEARCH_WIDTH_MAX（Argus 标题栏搜索）。
    pub fn search_width(client_width: f32) -> f32 {
        (client_width * 0.30).clamp(160.0, SEARCH_WIDTH_MAX)
    }

    pub fn toggle_always_on_top(&mut self) {
        self.always_on_top = !self.always_on_top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_width_clamps() {
        assert!((CaptionLayout::search_width(100.0) - 160.0).abs() < 0.01);
        assert!((CaptionLayout::search_width(2000.0) - SEARCH_WIDTH_MAX).abs() < 0.01);
        assert!((CaptionLayout::search_width(1000.0) - 300.0).abs() < 0.01);
    }
}
