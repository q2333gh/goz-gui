//! 自绘滚动条几何（对齐 Argus TableBody 滚动轨）。

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarMetrics {
    pub track_height: f32,
    pub thumb_height: f32,
    pub thumb_y: f32,
    pub thumb_width: f32,
}

impl ScrollbarMetrics {
    pub const WIDTH: f32 = 10.0;
    pub const MIN_THUMB: f32 = 24.0;

    /// 由内容高度 / 视口 / 当前 scroll_y 计算拇指位置。
    pub fn compute(
        content_height: f32,
        viewport_height: f32,
        scroll_y: f32,
        track_height: f32,
    ) -> Option<Self> {
        if content_height <= viewport_height || viewport_height <= 0.0 || track_height <= 0.0 {
            return None;
        }
        let ratio = (viewport_height / content_height).clamp(0.05, 1.0);
        let thumb_height = (track_height * ratio)
            .max(Self::MIN_THUMB)
            .min(track_height);
        let max_scroll = (content_height - viewport_height).max(1.0);
        let travel = (track_height - thumb_height).max(0.0);
        let thumb_y = (scroll_y / max_scroll).clamp(0.0, 1.0) * travel;
        Some(Self {
            track_height,
            thumb_height,
            thumb_y,
            thumb_width: Self::WIDTH,
        })
    }

    /// 拖拇指：把指针 y（相对轨顶）映射回 scroll_y。
    pub fn scroll_from_thumb_y(
        thumb_center_y: f32,
        content_height: f32,
        viewport_height: f32,
        track_height: f32,
    ) -> f32 {
        let Some(m) = Self::compute(content_height, viewport_height, 0.0, track_height) else {
            return 0.0;
        };
        let travel = (track_height - m.thumb_height).max(1.0);
        let t = ((thumb_center_y - m.thumb_height * 0.5) / travel).clamp(0.0, 1.0);
        let max_scroll = (content_height - viewport_height).max(0.0);
        t * max_scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_when_content_fits() {
        assert!(ScrollbarMetrics::compute(100.0, 200.0, 0.0, 200.0).is_none());
    }

    #[test]
    fn thumb_moves_with_scroll() {
        let a = ScrollbarMetrics::compute(1000.0, 200.0, 0.0, 200.0).unwrap();
        let b = ScrollbarMetrics::compute(1000.0, 200.0, 800.0, 200.0).unwrap();
        assert!(b.thumb_y > a.thumb_y);
        assert!(a.thumb_height >= ScrollbarMetrics::MIN_THUMB);
    }

    #[test]
    fn drag_maps_ends() {
        let y0 = ScrollbarMetrics::scroll_from_thumb_y(0.0, 1000.0, 200.0, 200.0);
        let y1 = ScrollbarMetrics::scroll_from_thumb_y(200.0, 1000.0, 200.0, 200.0);
        assert!(y0 < 1.0);
        assert!((y1 - 800.0).abs() < 1.0);
    }
}
