//! 虚拟表：行窗口（像素行高驱动）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWindow {
    pub first: usize,
    pub count: usize,
    pub total: usize,
}

impl RowWindow {
    pub fn compute(scroll_y: f32, viewport_h: f32, row_h: f32, total: usize) -> Self {
        let row_h = row_h.max(1.0);
        let first = (scroll_y / row_h).floor().max(0.0) as usize;
        let visible = (viewport_h / row_h).ceil() as usize + 2;
        let first = if total == 0 { 0 } else { first.min(total - 1) };
        let count = visible.min(total.saturating_sub(first));
        Self {
            first,
            count,
            total,
        }
    }

    pub fn end(self) -> usize {
        self.first.saturating_add(self.count).min(self.total)
    }
}

#[derive(Debug, Clone)]
pub struct VirtualTableState {
    pub scroll_y: f32,
    pub row_height: f32,
    pub viewport_height: f32,
}

impl Default for VirtualTableState {
    fn default() -> Self {
        Self {
            scroll_y: 0.0,
            row_height: 28.0,
            viewport_height: 480.0,
        }
    }
}

impl VirtualTableState {
    pub fn window(&self, total: usize) -> RowWindow {
        RowWindow::compute(self.scroll_y, self.viewport_height, self.row_height, total)
    }

    pub fn scroll_by(&mut self, dy: f32, total: usize) {
        let max_y = (total as f32 * self.row_height - self.viewport_height).max(0.0);
        self.scroll_y = (self.scroll_y + dy).clamp(0.0, max_y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_overscan_stays_in_bounds() {
        let st = VirtualTableState::default();
        let w = st.window(100);
        assert_eq!(w.first, 0);
        assert!(w.end() <= 100);
    }

    #[test]
    fn scroll_by_clamps_to_content() {
        let mut st = VirtualTableState::default();
        st.scroll_by(10_000.0, 10);
        let max_y = (10.0 * st.row_height - st.viewport_height).max(0.0);
        assert!((st.scroll_y - max_y).abs() < 0.01);
    }
}
