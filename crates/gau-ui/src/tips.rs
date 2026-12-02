//! 行提示时序（对齐 Argus tips：停稳 250ms 才重建，500ms 显示）。

use std::time::{Duration, Instant};

pub const HOVER_SETTLE: Duration = Duration::from_millis(250);
pub const TIP_SHOW_AFTER: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Default)]
pub struct TipController {
    hover_row: Option<usize>,
    hover_since: Option<Instant>,
    visible: bool,
    text: String,
}

impl TipController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_hover_row(&mut self, row: Option<usize>) {
        if self.hover_row != row {
            self.hover_row = row;
            self.hover_since = Some(Instant::now());
            self.visible = false;
            self.text.clear();
        }
    }

    /// 每帧/tick 调用：返回是否应重建 tip 文案（停稳 250ms）。
    pub fn should_rebuild_text(&self) -> bool {
        match (self.hover_row, self.hover_since) {
            (Some(_), Some(t)) => t.elapsed() >= HOVER_SETTLE && self.text.is_empty(),
            _ => false,
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn tick_visibility(&mut self) -> bool {
        let show = matches!(
            (self.hover_row, self.hover_since),
            (Some(_), Some(t)) if t.elapsed() >= TIP_SHOW_AFTER && !self.text.is_empty()
        );
        self.visible = show;
        show
    }

    pub fn visible_text(&self) -> Option<&str> {
        if self.visible && !self.text.is_empty() {
            Some(self.text.as_str())
        } else {
            None
        }
    }

    pub fn hover_row(&self) -> Option<usize> {
        self.hover_row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn rebuild_after_settle() {
        let mut tip = TipController::new();
        tip.on_hover_row(Some(3));
        assert!(!tip.should_rebuild_text());
        thread::sleep(HOVER_SETTLE + Duration::from_millis(20));
        assert!(tip.should_rebuild_text());
        tip.set_text("C:\\\\foo\\\\bar");
        assert!(!tip.should_rebuild_text());
        thread::sleep(TIP_SHOW_AFTER - HOVER_SETTLE + Duration::from_millis(20));
        assert!(tip.tick_visibility());
        assert_eq!(tip.visible_text(), Some("C:\\\\foo\\\\bar"));
    }
}
