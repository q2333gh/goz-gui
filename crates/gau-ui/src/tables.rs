//! 虚拟表：行窗口、列定义、宽度 glide、CellValues 缓存、选择与滚动隔离。
//!
//! ## Scroll isolate
//!
//! When [`ScrollIsolate::isolate_vertical`] is true, a vertical scroll of the
//! table body should redraw **only** the body region (Argus
//! `request_isolated_view_redraw` / TableBody). Ancestors (header, page chrome,
//! navigation) **replay** their cached views instead of rebuilding. Horizontal
//! scroll and column-resize may still dirty the header. This flag is the
//! headless/logic-layer contract; the Windows view wires it to GPUI isolate APIs.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 表体可见窗口。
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

/// 列定义（Argus 取向：id / 标签 / 宽 / 下限 / flex）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnDef {
    pub id: &'static str,
    pub label: &'static str,
    pub width: f32,
    pub min_width: f32,
    /// 剩余水平空间按 flex 列均分；非 flex 列保持 `width`。
    pub flex: bool,
}

impl ColumnDef {
    pub const fn fixed(id: &'static str, label: &'static str, width: f32, min_width: f32) -> Self {
        Self {
            id,
            label,
            width,
            min_width,
            flex: false,
        }
    }

    pub const fn flex_col(
        id: &'static str,
        label: &'static str,
        width: f32,
        min_width: f32,
    ) -> Self {
        Self {
            id,
            label,
            width,
            min_width,
            flex: true,
        }
    }
}

/// 搜索结果默认列。
pub fn search_columns() -> Vec<ColumnDef> {
    vec![
        ColumnDef::flex_col("name", "Name", 180.0, 72.0),
        ColumnDef::fixed("ext", "Extension", 56.0, 40.0),
        ColumnDef::fixed("type", "Type", 100.0, 64.0),
        ColumnDef::flex_col("path", "Path", 280.0, 100.0),
        ColumnDef::fixed("size", "Size", 72.0, 48.0),
        ColumnDef::fixed("modified", "Date Modified", 120.0, 90.0),
    ]
}

/// 列宽拖拽 / 钳制。
#[derive(Debug, Clone, Copy)]
pub struct ColumnResize {
    pub min_width: f32,
    pub max_width: f32,
}

impl Default for ColumnResize {
    fn default() -> Self {
        Self {
            min_width: 48.0,
            max_width: 1200.0,
        }
    }
}

impl ColumnResize {
    pub fn clamp(self, width: f32) -> f32 {
        width.clamp(self.min_width.max(1.0), self.max_width.max(self.min_width))
    }

    /// 相对当前宽拖动 `delta`，钳制后返回。
    pub fn apply(self, current: f32, delta: f32) -> f32 {
        self.clamp(current + delta)
    }
}

/// 列宽 glide 时长（对齐 Argus widths::RESIZE ≈ 240ms）。
pub const WIDTH_GLIDE_MS: u64 = 240;

/// WidthGlide-ish：`from → to` 上按 progress∈[0,1] 插值（ease-out 近似）。
#[derive(Debug, Clone, Copy)]
pub struct WidthGlide {
    pub from: f32,
    pub to: f32,
    pub started: Instant,
    pub duration: Duration,
}

impl WidthGlide {
    pub fn new(from: f32, to: f32) -> Self {
        Self {
            from,
            to,
            started: Instant::now(),
            duration: Duration::from_millis(WIDTH_GLIDE_MS),
        }
    }

    pub fn progress_at(self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        let d = self.duration.as_secs_f32().max(1e-6);
        (elapsed / d).clamp(0.0, 1.0)
    }

    pub fn at(self, now: Instant) -> f32 {
        lerp_ease(self.from, self.to, self.progress_at(now))
    }

    pub fn done(self, now: Instant) -> bool {
        self.progress_at(now) >= 1.0
    }
}

/// 线性插值 + 简易 ease-out（`1-(1-t)^2`），对齐 Argus move 曲线精神。
pub fn lerp_ease(from: f32, to: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let eased = 1.0 - (1.0 - t) * (1.0 - t);
    from + (to - from) * eased
}

/// 单元格显示缓存：键 = 行 id + 列 id；主题 / 单位 / 查询 / 排序变化时整表失效。
#[derive(Debug, Default, Clone)]
pub struct CellValues {
    theme: String,
    units: String,
    query: String,
    sort_key: String,
    values: HashMap<(String, String), String>,
}

impl CellValues {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// 配置缓存依赖；任一变化则清空。
    pub fn configure(&mut self, theme: &str, units: &str, query: &str, sort_key: &str) {
        if self.theme != theme
            || self.units != units
            || self.query != query
            || self.sort_key != sort_key
        {
            self.values.clear();
            self.theme = theme.into();
            self.units = units.into();
            self.query = query.into();
            self.sort_key = sort_key.into();
        }
    }

    pub fn invalidate(&mut self) {
        self.values.clear();
    }

    pub fn get_or_insert(
        &mut self,
        row_id: &str,
        column_id: &str,
        compute: impl FnOnce() -> String,
    ) -> &str {
        let key = (row_id.to_string(), column_id.to_string());
        self.values.entry(key).or_insert_with(compute).as_str()
    }

    pub fn get(&self, row_id: &str, column_id: &str) -> Option<&str> {
        self.values
            .get(&(row_id.to_string(), column_id.to_string()))
            .map(|s| s.as_str())
    }
}

/// 选择模型：单选 / 连续范围 / 离散多选（Invert 后）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SelectionModel {
    pub primary: Option<usize>,
    /// 范围终点；`None` 表示仅单选（或由 `multi` 接管）。
    pub range_end: Option<usize>,
    /// 离散多选集合；非空时 `contains`/`indices` 以它为准。
    pub multi: std::collections::BTreeSet<usize>,
}

impl SelectionModel {
    pub fn clear(&mut self) {
        self.primary = None;
        self.range_end = None;
        self.multi.clear();
    }

    pub fn select_single(&mut self, index: usize) {
        self.primary = Some(index);
        self.range_end = None;
        self.multi.clear();
        self.multi.insert(index);
    }

    pub fn select_range(&mut self, from: usize, to: usize) {
        self.primary = Some(from);
        self.range_end = Some(to);
        self.multi.clear();
        let lo = from.min(to);
        let hi = from.max(to);
        self.multi.extend(lo..=hi);
    }

    pub fn set_multi(&mut self, indices: impl IntoIterator<Item = usize>, primary: Option<usize>) {
        self.multi = indices.into_iter().collect();
        self.primary = primary
            .filter(|i| self.multi.contains(i))
            .or_else(|| self.multi.iter().next().copied());
        self.range_end = None;
    }

    pub fn toggle(&mut self, index: usize) {
        if self.multi.contains(&index) {
            self.multi.remove(&index);
            if self.primary == Some(index) {
                self.primary = self.multi.iter().next().copied();
            }
        } else {
            self.multi.insert(index);
            self.primary = Some(index);
        }
        self.range_end = None;
    }

    pub fn contains(&self, index: usize) -> bool {
        if !self.multi.is_empty() {
            return self.multi.contains(&index);
        }
        match (self.primary, self.range_end) {
            (Some(a), Some(b)) => {
                let lo = a.min(b);
                let hi = a.max(b);
                index >= lo && index <= hi
            }
            (Some(a), None) => a == index,
            _ => false,
        }
    }

    pub fn indices(&self) -> Vec<usize> {
        if !self.multi.is_empty() {
            return self.multi.iter().copied().collect();
        }
        match (self.primary, self.range_end) {
            (Some(a), Some(b)) => {
                let lo = a.min(b);
                let hi = a.max(b);
                (lo..=hi).collect()
            }
            (Some(a), None) => vec![a],
            _ => Vec::new(),
        }
    }
}

/// 滚动隔离语义标志（见模块文档）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollIsolate {
    /// Vertical list scroll isolates to the table body view.
    pub isolate_vertical: bool,
}

impl Default for ScrollIsolate {
    fn default() -> Self {
        Self {
            isolate_vertical: true,
        }
    }
}

/// 通用虚拟表滚动状态。
#[derive(Debug, Clone)]
pub struct VirtualTableState {
    pub scroll_y: f32,
    pub row_height: f32,
    pub viewport_height: f32,
    pub columns: Vec<ColumnDef>,
    pub cell_values: CellValues,
    pub selection: SelectionModel,
    pub scroll_isolate: ScrollIsolate,
    /// 滚动条拖拽：指针 y 与 thumb 中心的偏移（窗口坐标）。
    pub scrollbar_drag_offset: Option<f32>,
    width_glides: HashMap<&'static str, WidthGlide>,
}

impl Default for VirtualTableState {
    fn default() -> Self {
        Self {
            scroll_y: 0.0,
            // Everything dense ≈ listview_item_high 15（voidtools forum /listview_item_high=15）。
            row_height: crate::theme::dimension_f32("resultRowHeight"),
            viewport_height: 480.0,
            columns: search_columns(),
            cell_values: CellValues::new(),
            selection: SelectionModel::default(),
            scroll_isolate: ScrollIsolate::default(),
            scrollbar_drag_offset: None,
            width_glides: HashMap::new(),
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

    pub fn column_mut(&mut self, id: &str) -> Option<&mut ColumnDef> {
        self.columns.iter_mut().find(|c| c.id == id)
    }

    pub fn resize_column(&mut self, id: &str, new_width: f32) -> Option<f32> {
        let (col_id, min_width, from) = {
            let col = self.column_mut(id)?;
            (col.id, col.min_width, col.width)
        };
        let policy = ColumnResize {
            min_width,
            max_width: ColumnResize::default().max_width,
        };
        let clamped = policy.clamp(new_width);
        if let Some(col) = self.column_mut(id) {
            col.width = clamped;
        }
        self.width_glides
            .insert(col_id, WidthGlide::new(from, clamped));
        Some(clamped)
    }

    pub fn displayed_width(&self, id: &str, now: Instant) -> Option<f32> {
        let col = self.columns.iter().find(|c| c.id == id)?;
        if let Some(g) = self.width_glides.get(id) {
            if !g.done(now) {
                return Some(g.at(now));
            }
        }
        Some(col.width)
    }

    pub fn on_sort_or_query_or_theme(
        &mut self,
        theme: &str,
        units: &str,
        query: &str,
        sort_key: &str,
    ) {
        self.cell_values.configure(theme, units, query, sort_key);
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
    fn row_window_bounds_property() {
        let cases: &[(f32, f32, f32, usize)] = &[
            (0.0, 360.0, 24.0, 0),
            (0.0, 360.0, 24.0, 1),
            (-10.0, 100.0, 20.0, 50),
            (9999.0, 200.0, 16.0, 30),
            (40.0, 1.0, 0.5, 10),
            (0.0, 0.0, 24.0, 5),
        ];
        for &(sy, vh, rh, total) in cases {
            let w = RowWindow::compute(sy, vh, rh, total);
            assert!(w.end() <= w.total);
            assert_eq!(w.count, w.end().saturating_sub(w.first));
            if total == 0 {
                assert_eq!(w.first, 0);
                assert_eq!(w.count, 0);
            } else {
                assert!(w.first < total);
            }
        }
    }

    #[test]
    fn scroll_by_clamps_to_content() {
        let mut st = VirtualTableState::default();
        st.scroll_by(10_000.0, 10);
        let max_y = (10.0 * st.row_height - st.viewport_height).max(0.0);
        assert!((st.scroll_y - max_y).abs() < 0.01);
    }

    #[test]
    fn resize_clamp_respects_min_width() {
        let policy = ColumnResize {
            min_width: 80.0,
            max_width: 400.0,
        };
        assert!((policy.clamp(10.0) - 80.0).abs() < 0.01);
        assert!((policy.clamp(900.0) - 400.0).abs() < 0.01);
        assert!((policy.apply(100.0, -50.0) - 80.0).abs() < 0.01);
    }

    #[test]
    fn width_glide_lerp_ends() {
        assert!((lerp_ease(10.0, 20.0, 0.0) - 10.0).abs() < 1e-6);
        assert!((lerp_ease(10.0, 20.0, 1.0) - 20.0).abs() < 1e-6);
        let mid = lerp_ease(0.0, 100.0, 0.5);
        assert!(mid > 50.0 && mid < 100.0);
    }

    #[test]
    fn cell_values_invalidate_on_theme_query_sort() {
        let mut cache = CellValues::new();
        cache.configure("light", "bytes", "", "name");
        cache.get_or_insert("row-1", "name", || "a".into());
        assert_eq!(cache.len(), 1);
        cache.configure("dark", "bytes", "", "name");
        assert!(cache.is_empty());
        cache.get_or_insert("row-1", "name", || "b".into());
        cache.configure("dark", "bytes", "q", "name");
        assert!(cache.is_empty());
        cache.get_or_insert("row-1", "name", || "c".into());
        cache.configure("dark", "bytes", "q", "size");
        assert!(cache.is_empty());
    }

    #[test]
    fn selection_single_and_range() {
        let mut sel = SelectionModel::default();
        sel.select_single(3);
        assert!(sel.contains(3));
        assert!(!sel.contains(2));
        sel.select_range(2, 5);
        assert_eq!(sel.indices(), vec![2, 3, 4, 5]);
    }

    #[test]
    fn scroll_isolate_defaults_vertical() {
        assert!(ScrollIsolate::default().isolate_vertical);
    }

    #[test]
    fn virtual_table_resize_column_clamps() {
        let mut st = VirtualTableState::default();
        let w = st.resize_column("name", 10.0).expect("name col");
        assert!(w >= 72.0);
    }
}
