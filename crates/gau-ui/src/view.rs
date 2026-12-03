//! Windows GPUI Desktop 渲染（Argus 控件面 + 分层区域）。

use std::path::Path;

use gau_host::{format_modified_ms, format_size, DataSourceKind, SortColumn, UI_TICK};
use gpui::{
    div, prelude::*, px, rgb, svg, App, Application, Bounds, Context, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, ScrollWheelEvent, SharedString, Styled, Timer, Window,
    WindowBounds, WindowHandle, WindowOptions,
};

use crate::assets::Assets;
use crate::caption::{CaptionButton, TITLEBAR_HEIGHT};
use crate::chrome::{
    highlight_spans, type_label, BuiltinFilter, LeftDock, ResultAction, ResultsView,
    BUILTIN_FILTERS, MENU_BAR,
};
use crate::dialogs::DialogKind;
use crate::dialogs::{DialogOutcome, DialogRequest};
use crate::i18n::LocalePref;
use crate::nav::Page;
use crate::regions::RegionKind;
use crate::scrollbar::ScrollbarMetrics;
use crate::state::AppState;
use crate::theme::{
    control, dimension_f32, font_mono, font_sans, font_size, line_height_factor,
    nav_rail_width_f32, radius, Palette, Rgba, ThemeMode,
};
use crate::window_chrome::{BackdropKind, WindowChrome};

fn gpui_rgba(c: Rgba) -> gpui::Rgba {
    gpui::Rgba {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn control_edge(p: &Palette) -> gpui::Div {
    div()
        .absolute()
        .left(px(3.))
        .right(px(3.))
        .bottom(px(-1.))
        .h(px(1.))
        .bg(gpui_rgba(p.control_edge))
}

/// UI 根：包装 [`AppState`]。
pub struct Desktop {
    pub state: AppState,
    focus: FocusHandle,
}

impl Desktop {
    pub fn new(host: gau_host::Host, cx: &mut Context<Self>) -> Self {
        Self {
            state: AppState::new(host),
            focus: cx.focus_handle(),
        }
    }

    fn handle_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let mods = &ev.keystroke.modifiers;

        // 对话框打开时吞掉其它快捷键，避免误开结果。
        if self.state.dialogs.is_open() {
            if key.eq_ignore_ascii_case("escape") {
                self.state.finish_dialog(DialogOutcome::Cancelled);
                cx.notify();
                return;
            }
            if key.eq_ignore_ascii_case("enter") {
                self.state.finish_dialog(DialogOutcome::Confirmed);
                cx.notify();
                return;
            }
            if self.state.dialogs.is_prompt() {
                if key.eq_ignore_ascii_case("backspace") {
                    if let Some(s) = self.state.dialogs.prompt_input_mut() {
                        s.pop();
                    }
                    cx.notify();
                    return;
                }
                if let Some(ch) = ev.keystroke.key_char.as_deref() {
                    if let Some(s) = self.state.dialogs.prompt_input_mut() {
                        for c in ch.chars() {
                            if !c.is_control() {
                                s.push(c);
                            }
                        }
                    }
                    cx.notify();
                }
            }
            return;
        }

        if key.eq_ignore_ascii_case("escape") {
            if self.state.flyout.open
                || self.state.search_chrome.menu_open.is_some()
                || self.state.search_chrome.context_row.is_some()
            {
                self.state.flyout.dismiss();
                self.state.search_chrome.close_menus();
                cx.notify();
                return;
            }
            if self.state.search_chrome.find_bar.visible {
                self.state.close_find_bar();
                cx.notify();
                return;
            }
            if !self.state.search.text.is_empty() {
                self.state.clear_search();
                cx.notify();
                return;
            }
        }

        if mods.control && key.eq_ignore_ascii_case("f") {
            self.state.open_find_bar();
            cx.notify();
            return;
        }

        if mods.control && key.eq_ignore_ascii_case("l") {
            self.state.search.focused = true;
            self.state.search_chrome.find_bar.focused = false;
            self.state.status = "search focused".into();
            cx.notify();
            return;
        }

        if key.eq_ignore_ascii_case("f3") {
            self.state.find_next(!mods.shift);
            cx.notify();
            return;
        }

        if mods.control && key.eq_ignore_ascii_case("comma") {
            self.state.navigate(Page::Settings);
            cx.notify();
            return;
        }

        if mods.control && key.eq_ignore_ascii_case("a") {
            self.state.select_all_results();
            cx.notify();
            return;
        }

        if mods.control && key.eq_ignore_ascii_case("c") {
            self.state.copy_selection(!mods.shift);
            cx.notify();
            return;
        }

        if key.eq_ignore_ascii_case("delete") {
            self.state.request_delete_selection(mods.shift);
            cx.notify();
            return;
        }

        if key.eq_ignore_ascii_case("f2") {
            self.state.request_rename_selection();
            cx.notify();
            return;
        }

        if key.eq_ignore_ascii_case("f5") {
            self.state.resync_search();
            self.state.apply_host_tick();
            self.state.status = "refresh".into();
            cx.notify();
            return;
        }

        // 方向键：在结果中移动（搜索保持可输入）
        if key.eq_ignore_ascii_case("arrowdown") || key == "down" {
            self.state.move_selection(1);
            cx.notify();
            return;
        }
        if key.eq_ignore_ascii_case("arrowup") || key == "up" {
            self.state.move_selection(-1);
            cx.notify();
            return;
        }
        if key.eq_ignore_ascii_case("pageDown") || key.eq_ignore_ascii_case("pagedown") {
            let page = (self.state.results_table.viewport_height
                / self.state.results_table.row_height.max(1.0))
            .floor() as isize;
            self.state.move_selection(page.max(1));
            cx.notify();
            return;
        }
        if key.eq_ignore_ascii_case("pageUp") || key.eq_ignore_ascii_case("pageup") {
            let page = (self.state.results_table.viewport_height
                / self.state.results_table.row_height.max(1.0))
            .floor() as isize;
            self.state.move_selection(-page.max(1));
            cx.notify();
            return;
        }
        if key.eq_ignore_ascii_case("home") && !self.state.search.focused {
            self.state
                .select_result(if self.state.snapshot.results.is_empty() {
                    None
                } else {
                    Some(0)
                });
            if let Some(0) = self.state.selected {
                self.state.ensure_row_visible(0);
            }
            cx.notify();
            return;
        }
        if key.eq_ignore_ascii_case("end") && !self.state.search.focused {
            let n = self.state.snapshot.results.len();
            if n > 0 {
                self.state.select_result(Some(n - 1));
                self.state.ensure_row_visible(n - 1);
            }
            cx.notify();
            return;
        }

        // 筛选栏：Ctrl+] / Ctrl+[；列宽 Alt+] / Alt+[
        if mods.control && (key == "]" || key == "[") {
            self.state.search_chrome.cycle_filter(key == "]");
            let idx = self.state.search_chrome.filter_idx;
            self.state.set_filter_idx(idx);
            cx.notify();
            return;
        }
        if mods.alt && (key == "]" || key == "[") {
            let delta = if key == "]" { 16.0 } else { -16.0 };
            let cur = self
                .state
                .results_table
                .displayed_width("name", std::time::Instant::now())
                .unwrap_or(220.0);
            self.state.results_table.resize_column("name", cur + delta);
            cx.notify();
            return;
        }

        if self.state.search_chrome.find_bar.visible && self.state.search_chrome.find_bar.focused {
            if key.eq_ignore_ascii_case("enter") {
                self.state.find_next(!mods.shift);
                cx.notify();
                return;
            }
            if key.eq_ignore_ascii_case("backspace") {
                self.state.search_chrome.find_bar.query.pop();
                cx.notify();
                return;
            }
            if let Some(ch) = ev.keystroke.key_char.as_deref() {
                for c in ch.chars() {
                    if !c.is_control() {
                        self.state.search_chrome.find_bar.query.push(c);
                    }
                }
                cx.notify();
            }
            return;
        }

        // Everything：Enter 打开选中项（搜索已实时更新）；Ctrl+Enter 推入历史
        if key.eq_ignore_ascii_case("enter") {
            if mods.control {
                let q = self.state.search.text.clone();
                self.state.submit_query(&q);
            } else {
                self.state.activate_selected(mods.shift);
            }
            cx.notify();
            return;
        }

        if key.eq_ignore_ascii_case("backspace") {
            self.state.search_backspace();
            self.state.apply_host_tick();
            cx.notify();
            return;
        }

        // 可打印字符始终进搜索框（即使刚点过结果行）
        if let Some(ch) = ev.keystroke.key_char.as_deref() {
            let mut typed = false;
            for c in ch.chars() {
                if !c.is_control() {
                    self.state.type_search_char(c);
                    typed = true;
                }
            }
            if typed {
                self.state.apply_host_tick();
                cx.notify();
            }
        }
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_mode(self.state.theme);
        let client_w = f32::from(window.bounds().size.width);
        let client_h = f32::from(window.bounds().size.height);
        let _compact = WindowChrome::compact_level(client_w);
        let zoom = self.state.chrome.content_zoom;
        window.set_rem_size(px(dimension_f32("unit") * zoom));
        // 结果区视口高度：总高 − 标题/菜单/工具/筛选/Find/状态 约值。
        let chrome_h = TITLEBAR_HEIGHT
            + 22.0
            + dimension_f32("toolbarHeight")
            + if self.state.search_chrome.show_filter_bar {
                26.0
            } else {
                0.0
            }
            + if self.state.search_chrome.find_bar.visible {
                28.0
            } else {
                0.0
            }
            + if self.state.search_chrome.show_status_bar {
                22.0
            } else {
                0.0
            }
            + dimension_f32("resultHeaderHeight");
        self.state.results_table.viewport_height = (client_h - chrome_h).max(120.0);

        for kind in [RegionKind::Navigation, RegionKind::Page] {
            if self.state.regions.should_replay(kind) {
                self.state.regions.mark_replayed(kind);
            }
        }

        let presence_opacity = self.state.presence.opacity();

        div()
            .id("desktop")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .bg(gpui_rgba(p.window_bg))
            .text_color(gpui_rgba(p.ink))
            .text_size(px(font_size()))
            .line_height(px(font_size() * line_height_factor()))
            .font_family(font_sans())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                this.handle_key(ev, cx);
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.state.results_table.scrollbar_drag_offset.is_some() {
                    let track_h = this.state.results_table.viewport_height;
                    let total = this.state.snapshot.results.len();
                    let content = match this.state.search_chrome.results_view {
                        ResultsView::Thumbnails => {
                            let rows = total.div_ceil(6).max(1) as f32;
                            rows * (88.0 + 8.0)
                        }
                        _ => total as f32 * this.state.results_table.row_height,
                    };
                    let y = f32::from(ev.position.y);
                    this.state.results_table.scroll_y = ScrollbarMetrics::scroll_from_thumb_y(
                        y % track_h.max(1.0),
                        content,
                        track_h,
                        track_h,
                    );
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this
                        .state
                        .results_table
                        .scrollbar_drag_offset
                        .take()
                        .is_some()
                    {
                        cx.notify();
                    }
                }),
            )
            .child(self.render_caption(p, cx))
            .child(self.render_menu_bar(p, cx))
            .child(self.render_toolbar(p, cx))
            .children(
                self.state
                    .search_chrome
                    .show_filter_bar
                    .then(|| self.render_filter_strip(p, cx)),
            )
            .children(
                self.state
                    .search_chrome
                    .find_bar
                    .visible
                    .then(|| self.render_find_bar(p, cx)),
            )
            .child(
                div()
                    .id("body")
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .opacity(presence_opacity)
                    .child(self.render_nav(p, cx))
                    .child(self.render_main(p, cx)),
            )
            .children(
                self.state
                    .search_chrome
                    .show_status_bar
                    .then(|| self.render_status(p, cx)),
            )
            .children(self.render_tip_overlay(p))
            .children(self.render_context_menu(p, cx))
            .children(self.render_dialog_overlay(p, cx))
            .children(self.render_flyout(p, cx))
    }
}

impl Desktop {
    fn render_caption(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let brand = self.state.caption.brand.clone();
        let title = self.state.caption.title.clone();
        div()
            .id("caption")
            .h(px(TITLEBAR_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .px(px(12.))
            .gap(px(8.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui_rgba(p.accent))
                    .child(brand),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(gpui_rgba(p.ink_2))
                    .child(title),
            )
            .child(self.caption_btn(CaptionButton::Minimize, p, cx))
            .child(self.caption_btn(CaptionButton::Maximize, p, cx))
            .child(self.caption_btn(CaptionButton::Close, p, cx))
    }

    fn caption_btn(
        &self,
        btn: CaptionButton,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = match btn {
            CaptionButton::Minimize => "—",
            CaptionButton::Maximize => "□",
            CaptionButton::Close => "×",
        };
        div()
            .id(btn.label())
            .w(px(36.))
            .h(px(24.))
            .rounded(px(radius::CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(gpui_rgba(p.ink_2))
            .hover(|s| s.bg(gpui_rgba(p.hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    match btn {
                        CaptionButton::Close => {
                            this.state.persist_session();
                            this.state.tray.apply(crate::tray::TrayAction::Quit);
                            this.state.status = "exit".into();
                            window.remove_window();
                        }
                        CaptionButton::Minimize => {
                            this.state.tray.apply(crate::tray::TrayAction::Hide);
                            this.state.status =
                                "minimized · tray icon not available in this build".into();
                            window.minimize_window();
                        }
                        CaptionButton::Maximize => {
                            this.state.caption.maximized = !this.state.caption.maximized;
                            this.state.status = if this.state.caption.maximized {
                                "maximized".into()
                            } else {
                                "restored".into()
                            };
                            window.zoom_window();
                        }
                    }
                    cx.notify();
                }),
            )
            .child(label)
    }

    fn menu_items(name: &str) -> &'static [&'static str] {
        match name {
            "File" => &[
                "New Window",
                "Open",
                "Open Path",
                "Rename",
                "Delete",
                "Export...",
                "Exit",
            ],
            "Edit" => &[
                "Copy",
                "Copy Name",
                "Paste",
                "Select All",
                "Invert Selection",
                "Find...",
            ],
            "Search" => &[
                "Match Case",
                "Match Path",
                "Match Whole Word",
                "Regex",
                "Match Content",
                "Advanced Search...",
            ],
            "View" => &[
                "Details",
                "List",
                "Thumbnails",
                "Preview",
                "Filter Bar",
                "Status Bar",
                "Refresh",
            ],
            "History" => &["Back", "Forward", "Restore Previous Session"],
            "Bookmarks" => &["Add to Bookmarks...", "Organize Bookmarks..."],
            "Tools" => &["Options...", "Run History"],
            "Help" => &["Search Syntax", "About goz-gui..."],
            "Index" => &["Index Status", "Force Rebuild"],
            _ => &[],
        }
    }

    fn render_menu_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = div()
            .id("menu-bar")
            .relative()
            .h(px(22.))
            .w_full()
            .flex()
            .items_center()
            .px(px(6.))
            .gap(px(2.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .text_size(px(11.));
        for (i, &name) in MENU_BAR.iter().enumerate() {
            let open = self.state.search_chrome.menu_open == Some(name);
            let mut item = div()
                .id(("menu", i))
                .relative()
                .h(px(20.))
                .px(px(8.))
                .rounded(px(radius::CONTROL))
                .flex()
                .items_center()
                .bg(gpui_rgba(if open { p.selected } else { p.layer_strong }))
                .text_color(gpui_rgba(p.ink))
                .hover(|s| s.bg(gpui_rgba(p.hover)))
                .child(name)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.state.search_chrome.toggle_menu(name);
                        this.state.status = format!("menu · {name}");
                        cx.notify();
                    }),
                );
            if open {
                let mut drop = div()
                    .id(("menu-drop", i))
                    .absolute()
                    .left(px(0.))
                    .top(px(22.))
                    .min_w(px(180.))
                    .rounded(px(radius::FLYOUT))
                    .border_1()
                    .border_color(gpui_rgba(p.stroke_strong))
                    .bg(gpui_rgba(p.layer_strong))
                    .py(px(4.));
                for (j, &cmd) in Self::menu_items(name).iter().enumerate() {
                    let menu_name = name;
                    drop = drop.child(
                        div()
                            .id(("menu-item", i * 32 + j))
                            .h(px(24.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .hover(|s| s.bg(gpui_rgba(p.hover)))
                            .child(cmd)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.state.run_menu_command(menu_name, cmd);
                                    if this.state.pending_new_window {
                                        this.state.pending_new_window = false;
                                        open_secondary_window(this.state.host.clone(), cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    );
                }
                item = item.child(drop);
            }
            bar = bar.child(item);
        }
        bar
    }

    fn render_find_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.state.search_chrome.find_bar.query.clone();
        let case = self.state.search_chrome.find_bar.match_case;
        let hi = self.state.search_chrome.find_bar.highlight_all;
        div()
            .id("find-bar")
            .h(px(28.))
            .w_full()
            .px(px(8.))
            .gap(px(6.))
            .flex()
            .items_center()
            .bg(gpui_rgba(p.layer))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .text_size(px(11.))
            .child(
                div()
                    .text_color(gpui_rgba(p.ink_2))
                    .child("Find in results"),
            )
            .child(
                div()
                    .id("find-input")
                    .flex_1()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(px(radius::CONTROL))
                    .border_1()
                    .border_color(gpui_rgba(if self.state.search_chrome.find_bar.focused {
                        p.accent
                    } else {
                        p.stroke
                    }))
                    .bg(gpui_rgba(p.control))
                    .flex()
                    .items_center()
                    .child(if q.is_empty() {
                        SharedString::from("Type to find…")
                    } else {
                        SharedString::from(q)
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.state.search_chrome.find_bar.focused = true;
                            this.state.search.focused = false;
                            window.focus(&this.focus);
                            cx.notify();
                        }),
                    ),
            )
            .child(self.tool_btn("find-prev", "▴", false, p, cx, |this, _| {
                this.state.find_next(false);
            }))
            .child(self.tool_btn("find-next", "▾", false, p, cx, |this, _| {
                this.state.find_next(true);
            }))
            .child(self.tool_btn("find-case", "Aa", case, p, cx, |this, _| {
                this.state.search_chrome.find_bar.match_case =
                    !this.state.search_chrome.find_bar.match_case;
            }))
            .child(self.tool_btn("find-hi", "Highlight", hi, p, cx, |this, _| {
                this.state.search_chrome.find_bar.highlight_all =
                    !this.state.search_chrome.find_bar.highlight_all;
                this.state
                    .regions
                    .invalidate(RegionKind::TableBody, "find-hi");
            }))
            .child(self.tool_btn("find-close", "×", false, p, cx, |this, _| {
                this.state.close_find_bar();
            }))
    }

    fn tool_btn(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        active: bool,
        p: Palette,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Desktop, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(22.))
            .px(px(6.))
            .rounded(px(radius::CONTROL))
            .bg(gpui_rgba(if active { p.selected } else { p.control }))
            .border_1()
            .border_color(gpui_rgba(if active { p.accent } else { p.stroke }))
            .flex()
            .items_center()
            .text_size(px(11.))
            .text_color(gpui_rgba(if active { p.accent } else { p.ink_2 }))
            .child(label.into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    on_click(this, cx);
                    cx.notify();
                }),
            )
    }

    fn render_toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.state.search.text.clone();
        let placeholder = self.state.tr("toolbar.search_placeholder");
        let focused = self.state.search.focused;
        div()
            .id("toolbar")
            .h(px(dimension_f32("toolbarHeight")))
            .w_full()
            .flex()
            .items_center()
            .px(px(8.))
            .gap(px(6.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .child(self.tool_btn("hist-back", "◀", false, p, cx, |this, _| {
                this.state.history_back();
            }))
            .child(self.tool_btn("hist-fwd", "▶", false, p, cx, |this, _| {
                this.state.history_forward();
            }))
            .child(
                div()
                    .id("search-box")
                    .relative()
                    .flex_1()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.control))
                    .border_1()
                    .border_color(gpui_rgba(if focused { p.accent } else { p.stroke }))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .text_size(px(12.))
                            .text_color(gpui_rgba(if q.is_empty() { p.ink_3 } else { p.ink }))
                            .child(if q.is_empty() {
                                SharedString::from(placeholder)
                            } else {
                                SharedString::from(q)
                            }),
                    )
                    .child(self.tool_btn("search-clear", "×", false, p, cx, |this, _| {
                        this.state.clear_search();
                    }))
                    .child(self.tool_btn("search-hist", "▾", false, p, cx, |this, _| {
                        this.state.flyout.open_menu("history");
                    }))
                    .child(control_edge(&p))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.state.search.focused = true;
                            window.focus(&this.focus);
                            this.state.regions.invalidate(RegionKind::Toolbar, "focus");
                            cx.notify();
                        }),
                    ),
            )
            .child(self.tool_btn(
                "match-case",
                "Aa",
                self.state.search_chrome.match_case,
                p,
                cx,
                |this, _| this.state.toggle_match_case(),
            ))
            .child(self.tool_btn(
                "match-path",
                "Path",
                self.state.search_chrome.match_path,
                p,
                cx,
                |this, _| this.state.toggle_match_path(),
            ))
            .child(self.tool_btn(
                "match-ww",
                "Ww",
                self.state.search_chrome.match_whole_word,
                p,
                cx,
                |this, _| this.state.toggle_match_whole_word(),
            ))
            .child(self.tool_btn(
                "match-regex",
                ".*",
                self.state.search_chrome.match_regex,
                p,
                cx,
                |this, _| this.state.toggle_match_regex(),
            ))
            .child(self.tool_btn(
                "match-content",
                "Cont",
                self.state.search_chrome.match_content,
                p,
                cx,
                |this, _| this.state.toggle_match_content(),
            ))
            .child(self.tool_btn(
                "theme-btn",
                self.state.tr("toolbar.theme"),
                false,
                p,
                cx,
                |this, _| {
                    this.state.flyout.open_menu("theme");
                },
            ))
            .child(self.tool_btn("about-btn", "?", false, p, cx, |this, _| {
                let zh = this.state.zh;
                this.state.dialogs.show(DialogRequest::about(zh));
            }))
    }

    fn render_filter_strip(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.state.search_chrome.filter_idx;
        let mut strip = div()
            .id("filter-strip")
            .h(px(26.))
            .w_full()
            .px(px(8.))
            .gap(px(4.))
            .flex()
            .items_center()
            .bg(gpui_rgba(p.layer))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .text_size(px(11.));
        for (i, f) in BUILTIN_FILTERS.iter().enumerate() {
            let BuiltinFilter { name, .. } = *f;
            let on = i == active;
            strip = strip.child(
                div()
                    .id(("filt", i))
                    .h(px(20.))
                    .px(px(8.))
                    .rounded(px(radius::CONTROL))
                    .flex()
                    .items_center()
                    .bg(gpui_rgba(if on { p.selected } else { p.control }))
                    .border_1()
                    .border_color(gpui_rgba(if on { p.accent } else { p.stroke }))
                    .text_color(gpui_rgba(if on { p.accent } else { p.ink_2 }))
                    .hover(|s| s.bg(gpui_rgba(p.hover)))
                    .child(name)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.set_filter_idx(i);
                            cx.notify();
                        }),
                    ),
            );
        }
        strip
    }

    fn render_nav(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rail = div()
            .id("nav")
            .w(px(nav_rail_width_f32()))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .py(px(8.))
            .px(px(8.))
            .bg(gpui_rgba(p.layer))
            .border_r_1()
            .border_color(gpui_rgba(p.stroke));

        for &page in Page::SIDEBAR {
            let active = match page {
                Page::Search => {
                    self.state.page == Page::Search
                        && self.state.search_chrome.left_dock == LeftDock::None
                }
                Page::Folders => self.state.search_chrome.left_dock == LeftDock::Folders,
                Page::Filters => self.state.search_chrome.left_dock == LeftDock::Filters,
                Page::Bookmarks => self.state.search_chrome.left_dock == LeftDock::Bookmarks,
                Page::Settings => self.state.page == Page::Settings,
            };
            let label = self.state.tr(match page {
                Page::Search => "nav.search",
                Page::Folders => "nav.folders",
                Page::Filters => "nav.filters",
                Page::Bookmarks => "nav.bookmarks",
                Page::Settings => "nav.settings",
            });
            let item = div()
                .id(page.id())
                .h(px(30.))
                .w_full()
                .px(px(8.))
                .rounded(px(radius::CARD))
                .flex()
                .items_center()
                .gap(px(8.))
                .bg(gpui_rgba(if active { p.selected } else { p.layer }))
                .text_color(gpui_rgba(if active { p.accent } else { p.ink }))
                .text_size(px(12.))
                .hover(|s| s.bg(gpui_rgba(p.hover)))
                .child(
                    svg()
                        .path(page.icon_path())
                        .size(px(14.))
                        .text_color(gpui_rgba(if active { p.accent } else { p.ink_2 })),
                )
                .child(div().child(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.state.navigate(page);
                        cx.notify();
                    }),
                );
            rail = rail.child(item);
        }
        rail
    }

    fn render_main(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        if self.state.page == Page::Settings {
            return div()
                .id("main")
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(self.render_settings(p, cx))
                .into_any_element();
        }
        let mut page = div()
            .id("search-page")
            .flex_1()
            .flex()
            .min_h(px(0.))
            .min_w(px(0.));
        let dock = |inner: gpui::AnyElement| {
            div()
                .w(px(220.))
                .h_full()
                .min_h(px(0.))
                .border_r_1()
                .border_color(gpui_rgba(p.stroke))
                .bg(gpui_rgba(p.layer))
                .child(inner)
        };
        match self.state.search_chrome.left_dock {
            LeftDock::Folders => {
                page = page.child(dock(self.render_folders(p, cx).into_any_element()))
            }
            LeftDock::Filters => {
                page = page.child(dock(self.render_filters(p, cx).into_any_element()))
            }
            LeftDock::Bookmarks => {
                page = page.child(dock(self.render_bookmarks(p, cx).into_any_element()))
            }
            LeftDock::None => {}
        }
        page = page.child(self.render_results(p, cx));
        if self.state.search_chrome.show_preview {
            page = page.child(self.render_preview_pane(p));
        }
        div()
            .id("main")
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(page)
            .into_any_element()
    }

    fn render_preview_pane(&self, p: Palette) -> impl IntoElement {
        let title = self.state.tr("preview.title");
        let body = if let Some(err) = &self.state.preview.error {
            err.clone()
        } else if self.state.preview.text.is_empty() {
            self.state.tr("preview.empty").to_string()
        } else {
            self.state.preview.text.clone()
        };
        div()
            .id("preview")
            .w(px(280.))
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(gpui_rgba(p.stroke))
            .bg(gpui_rgba(p.layer))
            .child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(gpui_rgba(p.stroke))
                    .text_size(px(12.))
                    .text_color(gpui_rgba(p.ink_2))
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(12.))
                    .text_size(px(12.))
                    .font_family(font_mono())
                    .text_color(gpui_rgba(p.ink))
                    .overflow_hidden()
                    .child(body),
            )
    }

    fn render_results(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        match self.state.search_chrome.results_view {
            ResultsView::Thumbnails => self.render_thumbnails(p, cx).into_any_element(),
            ResultsView::List => self.render_list_view(p, cx).into_any_element(),
            ResultsView::Details => self.render_details(p, cx).into_any_element(),
        }
    }

    fn render_list_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        // List = Name + Path only，行高与 Details 相同。
        let total = self.state.snapshot.results.len();
        let win = self.state.results_table.window(total);
        let content_h = total as f32 * self.state.results_table.row_height;
        let viewport_h = self.state.results_table.viewport_height;
        let scroll_y = self.state.results_table.scroll_y;
        let bar = ScrollbarMetrics::compute(content_h, viewport_h, scroll_y, viewport_h);
        let mut list = div()
            .id("result-list")
            .flex_1()
            .flex()
            .flex_col()
            .overflow_hidden();
        for idx in win.first..win.end() {
            if let Some(row) = self.state.snapshot.results.get(idx) {
                let selected = self.state.results_table.selection.contains(idx);
                let name = row.name.clone();
                let path = row.path.clone();
                let row_h = self.state.results_table.row_height;
                list = list.child(
                    div()
                        .id(("list-row", idx))
                        .h(px(row_h))
                        .w_full()
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(11.))
                        .bg(gpui_rgba(if selected { p.selected } else { p.window_bg }))
                        .hover(|s| s.bg(gpui_rgba(p.hover)))
                        .child(
                            div()
                                .w(px(220.))
                                .truncate()
                                .text_color(gpui_rgba(p.ink))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_color(gpui_rgba(p.ink_2))
                                .child(path),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                this.state.click_result_row_mods(
                                    idx,
                                    ev.modifiers.shift,
                                    ev.modifiers.control,
                                );
                                cx.notify();
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                this.state.select_result(Some(idx));
                                this.state.search_chrome.open_context_at(
                                    idx,
                                    f32::from(ev.position.x),
                                    f32::from(ev.position.y),
                                );
                                cx.notify();
                            }),
                        ),
                );
            }
        }
        let mut area = div().id("list-area").flex().flex_1().min_h(px(0.));
        area = area.child(list.flex_1());
        if let Some(m) = bar {
            area = area.child(self.render_scrollbar_track(p, cx, m, viewport_h, content_h, false));
        }
        div()
            .id("results-list")
            .flex_1()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .child(area)
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                if !this.state.results_table.scroll_isolate.isolate_vertical {
                    return;
                }
                let dy = f32::from(ev.delta.pixel_delta(px(1.)).y);
                let total = this.state.snapshot.results.len();
                this.state.results_table.scroll_by(-dy, total);
                cx.notify();
            }))
    }

    fn render_scrollbar_track(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
        m: ScrollbarMetrics,
        track_h: f32,
        content_h: f32,
        include_header: bool,
    ) -> impl IntoElement {
        let track_top = TITLEBAR_HEIGHT
            + 22.0
            + dimension_f32("toolbarHeight")
            + if self.state.search_chrome.show_filter_bar {
                26.0
            } else {
                0.0
            }
            + if self.state.search_chrome.find_bar.visible {
                28.0
            } else {
                0.0
            }
            + if include_header {
                dimension_f32("resultHeaderHeight")
            } else {
                0.0
            };
        div()
            .id("scrollbar")
            .w(px(ScrollbarMetrics::WIDTH))
            .h_full()
            .relative()
            .bg(gpui_rgba(p.layer))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let y = (f32::from(ev.position.y) - track_top).clamp(0.0, track_h);
                    let view = this.state.results_table.viewport_height;
                    this.state.results_table.scroll_y =
                        ScrollbarMetrics::scroll_from_thumb_y(y, content_h, view, track_h);
                    this.state.results_table.scrollbar_drag_offset =
                        Some(f32::from(ev.position.y) - (track_top + y));
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("thumb")
                    .absolute()
                    .top(px(m.thumb_y))
                    .left(px(1.))
                    .w(px(m.thumb_width - 2.))
                    .h(px(m.thumb_height))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.stroke_strong)),
            )
    }

    fn render_thumbnails(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.state.snapshot.results.len();
        const COLS: usize = 6;
        const CELL: f32 = 88.0;
        const GAP: f32 = 8.0;
        let row_stride = CELL + GAP;
        let rows = total.div_ceil(COLS).max(1);
        let content_h = rows as f32 * row_stride;
        let viewport_h = self.state.results_table.viewport_height.max(row_stride);
        let max_y = (content_h - viewport_h).max(0.0);
        let scroll_y = self.state.results_table.scroll_y.clamp(0.0, max_y);
        let bar = ScrollbarMetrics::compute(content_h, viewport_h, scroll_y, viewport_h);
        let first_row = ((scroll_y / row_stride) as usize).saturating_sub(1);
        let visible_rows = ((viewport_h / row_stride) as usize + 3).max(4);
        let end_row = (first_row + visible_rows).min(rows);

        let mut grid = div()
            .id("thumb-grid")
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(8.))
            .overflow_hidden();

        for r in first_row..end_row {
            let mut row_el = div().id(("thumb-row", r)).w_full().flex().gap(px(8.));
            for c in 0..COLS {
                let idx = r * COLS + c;
                if let Some(item) = self.state.snapshot.results.get(idx) {
                    let selected = self.state.results_table.selection.contains(idx);
                    let name = item.name.clone();
                    let glyph = if item.is_dir { "▸" } else { "▢" };
                    row_el = row_el.child(
                        div()
                            .id(("thumb", idx))
                            .w(px(CELL))
                            .h(px(CELL))
                            .rounded(px(radius::CARD))
                            .border_1()
                            .border_color(gpui_rgba(if selected { p.accent } else { p.stroke }))
                            .bg(gpui_rgba(if selected { p.selected } else { p.control }))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .text_color(gpui_rgba(p.ink_2))
                                    .child(glyph),
                            )
                            .child(
                                div()
                                    .w(px(CELL - 12.))
                                    .px(px(4.))
                                    .text_size(px(10.))
                                    .text_color(gpui_rgba(p.ink))
                                    .truncate()
                                    .child(name),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    this.state.click_result_row_mods(
                                        idx,
                                        ev.modifiers.shift,
                                        ev.modifiers.control,
                                    );
                                    cx.notify();
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    this.state.select_result(Some(idx));
                                    this.state.search_chrome.open_context_at(
                                        idx,
                                        f32::from(ev.position.x),
                                        f32::from(ev.position.y),
                                    );
                                    cx.notify();
                                }),
                            ),
                    );
                }
            }
            grid = grid.child(row_el);
        }

        let mut row_area = div().id("thumb-area").flex().flex_1().min_h(px(0.));
        row_area = row_area.child(grid.flex_1());
        if let Some(m) = bar {
            let track_h = viewport_h;
            let content_for_bar = content_h;
            let track_top = TITLEBAR_HEIGHT
                + 22.0
                + dimension_f32("toolbarHeight")
                + if self.state.search_chrome.show_filter_bar {
                    26.0
                } else {
                    0.0
                }
                + if self.state.search_chrome.find_bar.visible {
                    28.0
                } else {
                    0.0
                };
            row_area = row_area.child(
                div()
                    .id("thumb-scroll")
                    .w(px(ScrollbarMetrics::WIDTH))
                    .h_full()
                    .relative()
                    .bg(gpui_rgba(p.layer))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            let y = (f32::from(ev.position.y) - track_top).clamp(0.0, track_h);
                            this.state.results_table.scroll_y =
                                ScrollbarMetrics::scroll_from_thumb_y(
                                    y,
                                    content_for_bar,
                                    track_h,
                                    track_h,
                                );
                            this.state
                                .regions
                                .invalidate(RegionKind::TableBody, "scroll-click");
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .id("thumb-thumb")
                            .absolute()
                            .top(px(m.thumb_y))
                            .left(px(1.))
                            .w(px(m.thumb_width - 2.))
                            .h(px(m.thumb_height))
                            .rounded(px(radius::CONTROL))
                            .bg(gpui_rgba(p.stroke_strong)),
                    ),
            );
        }

        div()
            .id("results-thumbs")
            .flex_1()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(row_area)
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                if !this.state.results_table.scroll_isolate.isolate_vertical {
                    return;
                }
                let dy = f32::from(ev.delta.pixel_delta(px(1.)).y);
                const COLS: usize = 6;
                const CELL: f32 = 88.0;
                const GAP: f32 = 8.0;
                let total = this.state.snapshot.results.len();
                let rows = total.div_ceil(COLS).max(1) as f32;
                let content_h = rows * (CELL + GAP);
                let view_h = this.state.results_table.viewport_height.max(CELL + GAP);
                let max_y = (content_h - view_h).max(0.0);
                this.state.results_table.scroll_y =
                    (this.state.results_table.scroll_y - dy).clamp(0.0, max_y);
                this.state
                    .regions
                    .invalidate(RegionKind::TableBody, "scroll");
                cx.notify();
            }))
    }

    fn render_details(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.state.snapshot.results.len();
        let win = self.state.results_table.window(total);
        let content_h = total as f32 * self.state.results_table.row_height;
        let viewport_h = self.state.results_table.viewport_height;
        let scroll_y = self.state.results_table.scroll_y;
        let bar = ScrollbarMetrics::compute(content_h, viewport_h, scroll_y, viewport_h);

        let mut body = div()
            .id("results")
            .flex_1()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .min_w(px(0.));

        body = body.child(self.render_header_row(p, cx));

        let mut list = div()
            .id("result-rows")
            .flex_1()
            .flex()
            .flex_col()
            .overflow_hidden();

        for idx in win.first..win.end() {
            if let Some(row) = self.state.snapshot.results.get(idx) {
                let selected = self.state.results_table.selection.contains(idx);
                let name = row.name.clone();
                let path = row.path.clone();
                let size = if row.is_dir {
                    String::new()
                } else {
                    format_size(row.size)
                };
                let modified = format_modified_ms(row.modified_ms);
                let ext = if row.is_dir {
                    String::new()
                } else {
                    Path::new(&row.name)
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string()
                };
                let ty = type_label(&row.name, row.is_dir).to_string();
                let find_hi = {
                    let fb = &self.state.search_chrome.find_bar;
                    let q = fb.query.trim();
                    fb.visible
                        && fb.highlight_all
                        && !q.is_empty()
                        && if fb.match_case {
                            row.name.contains(q)
                        } else {
                            row.name
                                .to_ascii_lowercase()
                                .contains(&q.to_ascii_lowercase())
                        }
                };
                let name_w = self
                    .state
                    .results_table
                    .displayed_width("name", std::time::Instant::now())
                    .unwrap_or(180.0);
                let ext_w = self
                    .state
                    .results_table
                    .displayed_width("ext", std::time::Instant::now())
                    .unwrap_or(56.0);
                let type_w = self
                    .state
                    .results_table
                    .displayed_width("type", std::time::Instant::now())
                    .unwrap_or(96.0);
                let size_w = self
                    .state
                    .results_table
                    .displayed_width("size", std::time::Instant::now())
                    .unwrap_or(72.0);
                let mod_w = self
                    .state
                    .results_table
                    .displayed_width("modified", std::time::Instant::now())
                    .unwrap_or(120.0);
                let row_h = self.state.results_table.row_height;
                list = list.child(
                    div()
                        .id(("row", idx))
                        .h(px(row_h))
                        .w_full()
                        .px(px(2.))
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .text_size(px(9.))
                        .line_height(px(row_h))
                        .bg(gpui_rgba(if selected {
                            p.selected
                        } else if find_hi {
                            p.hover
                        } else {
                            p.window_bg
                        }))
                        .hover(|s| s.bg(gpui_rgba(p.hover)))
                        // Everything-dense: no per-row hairline (voidtools default).
                        .child(
                            div()
                                .w(px(11.))
                                .text_size(px(9.))
                                .line_height(px(row_h))
                                .text_color(gpui_rgba(p.ink_3))
                                .child(if row.is_dir { "▸" } else { "·" }),
                        )
                        .child({
                            let mut name_el = div().w(px(name_w)).truncate().flex().items_center();
                            if find_hi {
                                for (i, (piece, hi)) in highlight_spans(
                                    &name,
                                    &self.state.search_chrome.find_bar.query,
                                    self.state.search_chrome.find_bar.match_case,
                                )
                                .into_iter()
                                .enumerate()
                                {
                                    name_el = name_el.child(
                                        div()
                                            .id(("nh", idx * 32 + i))
                                            .text_color(gpui_rgba(if hi {
                                                p.accent
                                            } else {
                                                p.ink
                                            }))
                                            .child(piece),
                                    );
                                }
                            } else {
                                name_el = name_el.text_color(gpui_rgba(p.ink)).child(name);
                            }
                            name_el
                        })
                        .child(
                            div()
                                .w(px(ext_w))
                                .text_color(gpui_rgba(p.ink_2))
                                .truncate()
                                .child(ext),
                        )
                        .child(
                            div()
                                .w(px(type_w))
                                .text_color(gpui_rgba(p.ink_2))
                                .truncate()
                                .child(ty),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_color(gpui_rgba(p.ink_2))
                                .truncate()
                                .child(path),
                        )
                        .child(
                            div()
                                .w(px(size_w))
                                .text_color(gpui_rgba(p.ink_2))
                                .font_family(font_mono())
                                .text_size(px(9.))
                                .child(size),
                        )
                        .child(
                            div()
                                .w(px(mod_w))
                                .text_color(gpui_rgba(p.ink_2))
                                .font_family(font_mono())
                                .text_size(px(9.))
                                .child(modified),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                this.state.click_result_row_mods(
                                    idx,
                                    ev.modifiers.shift,
                                    ev.modifiers.control,
                                );
                                cx.notify();
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                this.state.select_result(Some(idx));
                                this.state.search_chrome.open_context_at(
                                    idx,
                                    f32::from(ev.position.x),
                                    f32::from(ev.position.y),
                                );
                                cx.notify();
                            }),
                        )
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            this.state.hover_result_row(Some(idx));
                            cx.notify();
                        })),
                );
            }
        }

        let mut row_area = div().id("row-area").flex().flex_1().min_h(px(0.));
        row_area = row_area.child(list.flex_1());
        if let Some(m) = bar {
            let track_h = viewport_h;
            let track_top = TITLEBAR_HEIGHT
                + 22.0
                + dimension_f32("toolbarHeight")
                + if self.state.search_chrome.show_filter_bar {
                    26.0
                } else {
                    0.0
                }
                + if self.state.search_chrome.find_bar.visible {
                    28.0
                } else {
                    0.0
                }
                + dimension_f32("resultHeaderHeight");
            row_area = row_area.child(
                div()
                    .id("scrollbar")
                    .w(px(ScrollbarMetrics::WIDTH))
                    .h_full()
                    .relative()
                    .bg(gpui_rgba(p.layer))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            let y = (f32::from(ev.position.y) - track_top).clamp(0.0, track_h);
                            let total = this.state.snapshot.results.len();
                            let content = total as f32 * this.state.results_table.row_height;
                            let view = this.state.results_table.viewport_height;
                            this.state.results_table.scroll_y =
                                ScrollbarMetrics::scroll_from_thumb_y(y, content, view, track_h);
                            this.state
                                .regions
                                .invalidate(RegionKind::TableBody, "scroll-click");
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .id("thumb")
                            .absolute()
                            .top(px(m.thumb_y))
                            .left(px(1.))
                            .w(px(m.thumb_width - 2.))
                            .h(px(m.thumb_height))
                            .rounded(px(radius::CONTROL))
                            .bg(gpui_rgba(p.stroke_strong)),
                    ),
            );
        }

        body.child(row_area)
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                if !this.state.results_table.scroll_isolate.isolate_vertical {
                    return;
                }
                let dy = f32::from(ev.delta.pixel_delta(px(1.)).y);
                let total = this.state.snapshot.results.len();
                this.state.results_table.scroll_by(-dy, total);
                this.state
                    .regions
                    .invalidate(RegionKind::TableBody, "scroll");
                cx.notify();
            }))
    }

    fn render_header_row(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mark = |col: SortColumn| {
            if self.state.snapshot.sort == col {
                if self.state.snapshot.sort_desc {
                    " ↓"
                } else {
                    " ↑"
                }
            } else {
                ""
            }
        };
        let name_w = self
            .state
            .results_table
            .displayed_width("name", std::time::Instant::now())
            .unwrap_or(180.0);
        let ext_w = self
            .state
            .results_table
            .displayed_width("ext", std::time::Instant::now())
            .unwrap_or(56.0);
        let type_w = self
            .state
            .results_table
            .displayed_width("type", std::time::Instant::now())
            .unwrap_or(96.0);
        let size_w = self
            .state
            .results_table
            .displayed_width("size", std::time::Instant::now())
            .unwrap_or(72.0);
        let mod_w = self
            .state
            .results_table
            .displayed_width("modified", std::time::Instant::now())
            .unwrap_or(120.0);
        let header_h = dimension_f32("resultHeaderHeight");
        div()
            .id("col-header")
            .h(px(header_h))
            .w_full()
            .px(px(2.))
            .flex()
            .items_center()
            .gap(px(3.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke_strong))
            .text_size(px(10.))
            .line_height(px(header_h))
            .text_color(gpui_rgba(p.ink_2))
            .child(div().w(px(11.)))
            .child(
                div()
                    .id("h-name")
                    .w(px(name_w))
                    .child(format!("Name{}", mark(SortColumn::Name)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Name);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("h-ext")
                    .w(px(ext_w))
                    .child(format!("Extension{}", mark(SortColumn::Extension)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Extension);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("h-type")
                    .w(px(type_w))
                    .child(format!("Type{}", mark(SortColumn::Type)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Type);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("h-path")
                    .flex_1()
                    .child(format!("Path{}", mark(SortColumn::Path)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Path);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("h-size")
                    .w(px(size_w))
                    .child(format!("Size{}", mark(SortColumn::Size)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Size);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("h-modified")
                    .w(px(mod_w))
                    .child(format!("Date Modified{}", mark(SortColumn::Modified)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Modified);
                            cx.notify();
                        }),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_list_page(
        &self,
        id: &'static str,
        title: &str,
        empty: &str,
        rows: Vec<(String, String)>,
        p: Palette,
        cx: &mut Context<Self>,
        on_activate: impl Fn(&mut Desktop, usize) + 'static + Clone,
        on_add: impl Fn(&mut Desktop) + 'static,
        on_remove: impl Fn(&mut Desktop, usize) + 'static + Clone,
        on_secondary: impl Fn(&mut Desktop, usize) + 'static + Clone,
        secondary_glyph: &'static str,
    ) -> impl IntoElement {
        let mut list = div()
            .id(SharedString::from(format!("{id}-list")))
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(8.))
            .pb(px(8.));
        if rows.is_empty() {
            list = list.child(
                div()
                    .px(px(8.))
                    .text_color(gpui_rgba(p.ink_3))
                    .child(empty.to_string()),
            );
        } else {
            for (i, (primary, secondary)) in rows.into_iter().enumerate() {
                let activate = on_activate.clone();
                let remove = on_remove.clone();
                let secondary_act = on_secondary.clone();
                list = list.child(
                    div()
                        .id((id, i))
                        .h(px(40.))
                        .px(px(8.))
                        .rounded(px(radius::CARD))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .hover(|s| s.bg(gpui_rgba(p.hover)))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .justify_center()
                                .child(div().truncate().child(primary))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(gpui_rgba(p.ink_3))
                                        .truncate()
                                        .child(secondary),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        activate(this, i);
                                        cx.notify();
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-sec-{i}")))
                                .w(px(22.))
                                .h(px(22.))
                                .rounded(px(radius::CONTROL))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(gpui_rgba(p.ink_3))
                                .hover(|s| s.bg(gpui_rgba(p.hover)).text_color(gpui_rgba(p.ink)))
                                .child(secondary_glyph)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        secondary_act(this, i);
                                        cx.notify();
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-del-{i}")))
                                .w(px(22.))
                                .h(px(22.))
                                .rounded(px(radius::CONTROL))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(gpui_rgba(p.ink_3))
                                .hover(|s| s.bg(gpui_rgba(p.hover)).text_color(gpui_rgba(p.ink)))
                                .child("×")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        remove(this, i);
                                        cx.notify();
                                    }),
                                ),
                        ),
                );
            }
        }
        div()
            .id(id)
            .flex_1()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(12.))
                    .pt(px(12.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_string()),
                    )
                    .child(self.tool_btn(
                        match id {
                            "folders" => "folders-add",
                            "filters" => "filters-add",
                            _ => "bookmarks-add",
                        },
                        "+",
                        false,
                        p,
                        cx,
                        move |this, _| on_add(this),
                    )),
            )
            .child(list)
    }

    fn render_folders(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .state
            .folders
            .entries
            .iter()
            .map(|e| {
                (
                    e.path.clone(),
                    if e.include { "include" } else { "exclude" }.into(),
                )
            })
            .collect();
        self.render_list_page(
            "folders",
            self.state.tr("folders.title"),
            self.state.tr("folders.empty"),
            rows,
            p,
            cx,
            |this, idx| {
                let Some(path) = this.state.folders.entries.get(idx).map(|e| e.path.clone()) else {
                    return;
                };
                let q = if path.contains(':') {
                    path.clone()
                } else {
                    format!("path:{path}")
                };
                this.state.submit_query(&q);
                this.state.navigate(Page::Search);
                this.state.status = format!("folder scope · {path}");
            },
            |this| this.state.add_folder_from_context(),
            |this, idx| {
                if let Some(path) = this.state.folders.entries.get(idx).map(|e| e.path.clone()) {
                    this.state.request_remove_folder(path);
                }
            },
            |this, idx| this.state.toggle_folder_include(idx),
            "⇄",
        )
    }

    fn render_filters(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .state
            .filters
            .entries
            .iter()
            .map(|e| (e.name.clone(), e.search.clone()))
            .collect();
        self.render_list_page(
            "filters",
            self.state.tr("filters.title"),
            self.state.tr("filters.empty"),
            rows,
            p,
            cx,
            |this, idx| {
                if let Some(q) = this.state.filters.apply_search(idx) {
                    let q = q.to_string();
                    this.state.submit_query(&q);
                    this.state.navigate(Page::Search);
                }
            },
            |this| this.state.add_filter_from_search(),
            |this, idx| this.state.request_remove_filter(idx),
            |this, idx| this.state.request_edit_filter(idx),
            "✎",
        )
    }

    fn render_bookmarks(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .state
            .bookmarks
            .entries
            .iter()
            .map(|e| (e.name.clone(), e.search.clone()))
            .collect();
        self.render_list_page(
            "bookmarks",
            self.state.tr("bookmarks.title"),
            self.state.tr("bookmarks.empty"),
            rows,
            p,
            cx,
            |this, idx| {
                if let Some(b) = this.state.bookmarks.entries.get(idx) {
                    let q = b.search.clone();
                    this.state.submit_query(&q);
                    this.state.navigate(Page::Search);
                }
            },
            |this| this.state.add_bookmark_from_context(),
            |this, idx| this.state.request_remove_bookmark(idx),
            |this, idx| this.state.request_edit_bookmark(idx),
            "✎",
        )
    }

    fn settings_row(
        &self,
        id: &'static str,
        label: &str,
        value: &str,
        p: Palette,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Desktop, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(control::HEIGHT))
            .px(px(control::PAD_X))
            .rounded(px(radius::CONTROL))
            .bg(gpui_rgba(p.control))
            .border_1()
            .border_color(gpui_rgba(p.stroke))
            .flex()
            .items_center()
            .justify_between()
            .child(div().child(format!("{label}: {value}")))
            .child(control_edge(&p))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    on_click(this, cx);
                    cx.notify();
                }),
            )
    }

    fn render_settings(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let hotkey = self
            .state
            .settings
            .hotkeys
            .enabled_chords()
            .first()
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| "off".into());
        let backdrop = self.state.chrome.effective_backdrop(false).as_str();
        div()
            .id("settings")
            .flex_1()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.state.tr("settings.title")),
            )
            .child(
                div()
                    .text_color(gpui_rgba(p.ink_2))
                    .child(self.state.tr("settings.intro")),
            )
            .child(self.settings_row(
                "set-theme",
                self.state.tr("settings.theme"),
                self.state.settings.theme.as_str(),
                p,
                cx,
                |this, _| {
                    this.state.settings.cycle_theme();
                    this.state.apply_settings();
                },
            ))
            .child(self.settings_row(
                "set-locale",
                self.state.tr("settings.language"),
                self.state.settings.locale.as_str(),
                p,
                cx,
                |this, _| {
                    this.state.settings.cycle_locale();
                    this.state.apply_settings();
                },
            ))
            .child(self.settings_row(
                "set-source",
                self.state.tr("settings.data_source"),
                self.state.settings.data_source.as_str(),
                p,
                cx,
                |this, _| {
                    this.state.settings.cycle_data_source();
                    this.state.apply_settings();
                },
            ))
            .child(self.settings_row(
                "set-hotkey",
                self.state.tr("settings.hotkey"),
                &format!(
                    "{} ({})",
                    if self.state.settings.hotkey_enabled {
                        "on"
                    } else {
                        "off"
                    },
                    hotkey
                ),
                p,
                cx,
                |this, _| {
                    let next = !this.state.settings.hotkey_enabled;
                    this.state.settings.set_hotkey_enabled(next);
                    this.state.apply_settings();
                    this.state.status = if next {
                        "hotkey · preference saved (OS RegisterHotKey not wired in GPUI build)"
                            .into()
                    } else {
                        "hotkey · off".into()
                    };
                },
            ))
            .child(
                self.settings_row("set-backdrop", "Backdrop", backdrop, p, cx, |this, _| {
                    this.state.chrome.backdrop = match this.state.chrome.backdrop {
                        BackdropKind::Mica => BackdropKind::Opaque,
                        BackdropKind::Opaque => BackdropKind::Mica,
                    };
                    this.state.status =
                        format!("backdrop · {}", this.state.chrome.backdrop.as_str());
                }),
            )
            .child(
                div()
                    .text_color(gpui_rgba(p.ink_3))
                    .text_size(px(12.))
                    .child(format!(
                        "Active: {} · {} · a11y: {}",
                        self.state.snapshot.active_source.as_str(),
                        self.state.snapshot.source_detail,
                        self.state.a11y.last_announcement
                    )),
            )
            .child(
                div()
                    .id("seed-lists")
                    .h(px(control::HEIGHT))
                    .px(px(control::PAD_X))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.control))
                    .border_1()
                    .border_color(gpui_rgba(p.stroke))
                    .flex()
                    .items_center()
                    .child(if self.state.zh {
                        "填充示例 Folders / Filters / Bookmarks"
                    } else {
                        "Seed sample Folders / Filters / Bookmarks"
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.folders.add(r"C:\");
                            this.state.filters.add("Rust", "ext:rs");
                            this.state.bookmarks.add("theme", "theme");
                            let _ = this.state.persist_lists();
                            this.state.status = "lists seeded".into();
                            cx.notify();
                        }),
                    ),
            )
    }

    fn render_status(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.state.snapshot.match_count;
        let matches = if self.state.zh {
            format!("{n} 个对象")
        } else {
            format!("{n} objects")
        };
        let sel = self
            .state
            .selected
            .and_then(|i| self.state.snapshot.results.get(i));
        let sel_info = sel
            .map(|r| {
                format!(
                    "{} · {}",
                    if r.is_dir {
                        String::new()
                    } else {
                        format_size(r.size)
                    },
                    format_modified_ms(r.modified_ms)
                )
            })
            .unwrap_or_default();
        let mut indicators = String::new();
        if self.state.search_chrome.match_case {
            indicators.push_str("Case ");
        }
        if self.state.search_chrome.match_path {
            indicators.push_str("Path ");
        }
        if self.state.search_chrome.match_whole_word {
            indicators.push_str("Ww ");
        }
        if self.state.search_chrome.match_regex {
            indicators.push_str("Regex ");
        }
        if self.state.search_chrome.match_content {
            indicators.push_str("Cont ");
        }
        let filter = self.state.search_chrome.active_filter().name;
        if filter != "Everything" {
            indicators.push_str(filter);
            indicators.push(' ');
        }
        let action = if !self.state.status.is_empty() && self.state.status != "ready" {
            self.state.status.clone()
        } else if !self.state.search_chrome.last_action.is_empty() {
            self.state.search_chrome.last_action.clone()
        } else {
            String::new()
        };
        let mid = if !action.is_empty() {
            format!(
                "{action}  ·  {}{} · {}ms · {}",
                indicators,
                self.state.snapshot.active_source.as_str(),
                self.state.snapshot.search_ms,
                self.state.snapshot.source_detail
            )
        } else {
            format!(
                "{}· {} · {}ms · {}",
                indicators,
                self.state.snapshot.active_source.as_str(),
                self.state.snapshot.search_ms,
                self.state.snapshot.source_detail
            )
        };
        let view = self.state.search_chrome.results_view;
        div()
            .id("status")
            .h(px(22.))
            .w_full()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .bg(gpui_rgba(p.layer))
            .border_t_1()
            .border_color(gpui_rgba(p.stroke))
            .text_size(px(11.))
            .text_color(gpui_rgba(p.ink_2))
            .child(matches)
            .child(div().flex_1().truncate().child(if sel_info.is_empty() {
                SharedString::from(mid)
            } else {
                SharedString::from(format!("{sel_info}  {mid}"))
            }))
            .child(
                div()
                    .id("view-details")
                    .px(px(6.))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(if view == ResultsView::Details {
                        p.selected
                    } else {
                        p.control
                    }))
                    .child("Details")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_results_view(ResultsView::Details);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("view-list")
                    .px(px(6.))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(if view == ResultsView::List {
                        p.selected
                    } else {
                        p.control
                    }))
                    .child("List")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_results_view(ResultsView::List);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("view-thumbs")
                    .px(px(6.))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(if view == ResultsView::Thumbnails {
                        p.selected
                    } else {
                        p.control
                    }))
                    .child("Thumbs")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_results_view(ResultsView::Thumbnails);
                            cx.notify();
                        }),
                    ),
            )
    }

    fn render_context_menu(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let _ = self.state.search_chrome.context_row?;
        let (x, y) = self
            .state
            .search_chrome
            .context_pos
            .unwrap_or((240.0, 160.0));
        let mut menu = div()
            .id("context-menu")
            .absolute()
            .left(px(x.min(900.0)))
            .top(px(y.min(640.0)))
            .min_w(px(180.))
            .rounded(px(radius::FLYOUT))
            .border_1()
            .border_color(gpui_rgba(p.stroke_strong))
            .bg(gpui_rgba(p.layer_strong))
            .py(px(4.))
            .text_size(px(12.));
        for (i, &action) in ResultAction::all().iter().enumerate() {
            menu = menu.child(
                div()
                    .id(("ctx", i))
                    .h(px(26.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .hover(|s| s.bg(gpui_rgba(p.hover)))
                    .child(action.label())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.run_result_action(action);
                            cx.notify();
                        }),
                    ),
            );
        }
        Some(menu)
    }

    fn render_tip_overlay(&self, p: Palette) -> Option<impl IntoElement> {
        let text = self.state.tips.visible_text()?.to_string();
        Some(
            div()
                .id("tip")
                .absolute()
                .bottom(px(40.))
                .left(px(200.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(radius::CARD))
                .bg(gpui_rgba(p.layer_strong))
                .border_1()
                .border_color(gpui_rgba(p.stroke))
                .text_size(px(12.))
                .text_color(gpui_rgba(p.ink))
                .child(text),
        )
    }

    fn render_dialog_overlay(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let dlg = self.state.dialogs.open.as_ref()?;
        let title = dlg.title.clone();
        let body = dlg.body.clone();
        let confirm = dlg.confirm_label.clone();
        let cancel = dlg.cancel_label.clone();
        let prompt = dlg.input.clone();
        let is_prompt = dlg.kind == DialogKind::Prompt;
        let presence = self.state.dialogs.presence();
        let mut panel = div()
            .id("dialog")
            .w(px(360.))
            .p(px(20.))
            .rounded(px(radius::LG))
            .bg(gpui_rgba(p.layer_strong))
            .border_1()
            .border_color(gpui_rgba(p.stroke_strong))
            .opacity(0.85 + 0.15 * presence)
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().text_color(gpui_rgba(p.ink_2)).child(body));
        if is_prompt {
            panel = panel.child(
                div()
                    .id("dlg-input")
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(radius::CONTROL))
                    .border_1()
                    .border_color(gpui_rgba(p.accent))
                    .bg(gpui_rgba(p.control))
                    .flex()
                    .items_center()
                    .child(SharedString::from(prompt.unwrap_or_default())),
            );
        }
        Some(
            div()
                .id("dialog-scrim")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .right(px(0.))
                .bottom(px(0.))
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::Rgba {
                    r: 0.,
                    g: 0.,
                    b: 0.,
                    a: 0.35 * presence,
                })
                .child(
                    panel.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .justify_end()
                            .child(if cancel.is_empty() {
                                div().into_any_element()
                            } else {
                                div()
                                    .id("dlg-cancel")
                                    .px(px(12.))
                                    .py(px(6.))
                                    .rounded(px(radius::CONTROL))
                                    .bg(gpui_rgba(p.control))
                                    .border_1()
                                    .border_color(gpui_rgba(p.stroke))
                                    .child(cancel)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.state.finish_dialog(DialogOutcome::Cancelled);
                                            cx.notify();
                                        }),
                                    )
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .id("dlg-ok")
                                    .px(px(12.))
                                    .py(px(6.))
                                    .rounded(px(radius::CONTROL))
                                    .bg(gpui_rgba(p.accent))
                                    .text_color(gpui_rgba(p.on_accent))
                                    .child(confirm)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.state.finish_dialog(DialogOutcome::Confirmed);
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    ),
                ),
        )
    }

    fn render_flyout(&self, p: Palette, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.state.flyout.open {
            return None;
        }
        debug_assert!(!self.state.flyout.style.drop_shadow);
        let kind = self.state.flyout.anchor_label.as_str();
        let top = TITLEBAR_HEIGHT
            + 22.0
            + dimension_f32("toolbarHeight")
            + if self.state.search_chrome.show_filter_bar {
                26.0
            } else {
                0.0
            }
            + if self.state.search_chrome.find_bar.visible {
                28.0
            } else {
                0.0
            };
        if kind == "history" {
            let mut panel = div()
                .id("history-flyout")
                .absolute()
                .top(px(top))
                .left(px(nav_rail_width_f32() + 80.))
                .min_w(px(220.))
                .max_w(px(360.))
                .p(px(6.))
                .rounded(px(radius::FLYOUT))
                .bg(gpui_rgba(p.layer_strong))
                .border_1()
                .border_color(gpui_rgba(p.stroke_strong))
                .flex()
                .flex_col()
                .gap(px(2.));
            if self.state.search_chrome.history.is_empty() {
                panel = panel.child(
                    div()
                        .h(px(28.))
                        .px(px(10.))
                        .text_color(gpui_rgba(p.ink_3))
                        .child("No history"),
                );
            } else {
                for (i, q) in self.state.search_chrome.history.iter().take(16).enumerate() {
                    let q = q.clone();
                    panel = panel.child(
                        div()
                            .id(("hist", i))
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(radius::CONTROL))
                            .flex()
                            .items_center()
                            .hover(|s| s.bg(gpui_rgba(p.hover)))
                            .child(q.clone())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.state.submit_query(&q);
                                    this.state.flyout.dismiss();
                                    cx.notify();
                                }),
                            ),
                    );
                }
            }
            return Some(panel.into_any_element());
        }
        Some(
            div()
                .id("theme-flyout")
                .absolute()
                .top(px(top))
                .right(px(12.))
                .w(px(160.))
                .p(px(6.))
                .rounded(px(radius::FLYOUT))
                .bg(gpui_rgba(p.layer_strong))
                .border_1()
                .border_color(gpui_rgba(p.stroke))
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(
                    [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System]
                        .into_iter()
                        .map(|mode| {
                            let label = mode.as_str();
                            div()
                                .id(SharedString::from(format!("theme-opt-{label}")))
                                .h(px(28.))
                                .px(px(10.))
                                .rounded(px(radius::CONTROL))
                                .flex()
                                .items_center()
                                .hover(|s| s.bg(gpui_rgba(p.hover)))
                                .child(label)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.state.theme = mode;
                                        this.state.settings.theme = mode;
                                        this.state.apply_settings();
                                        this.state.flyout.dismiss();
                                        cx.notify();
                                    }),
                                )
                        }),
                )
                .into_any_element(),
        )
    }
}

fn open_argus_window(host: gau_host::Host, cx: &mut App) -> WindowHandle<Desktop> {
    let bounds = Bounds::centered(None, gpui::size(px(1100.), px(720.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("goz · Argus UI".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        },
        move |window, cx| {
            window.set_rem_size(px(dimension_f32("unit")));
            cx.new(|cx| Desktop::new(host, cx))
        },
    )
    .expect("open window")
}

fn open_secondary_window(host: gau_host::Host, cx: &mut Context<Desktop>) {
    let bounds = Bounds::centered(None, gpui::size(px(1100.), px(720.)), cx);
    let Ok(handle) = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("goz · Argus UI".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        },
        move |window, cx| {
            window.set_rem_size(px(dimension_f32("unit")));
            cx.new(|cx| Desktop::new(host, cx))
        },
    ) else {
        return;
    };
    spawn_ticker(handle, cx);
}

pub fn run_gpui_app(host: gau_host::Host) {
    let _ = (
        rgb(0x0067c0),
        ThemeMode::Light,
        DataSourceKind::Auto,
        LocalePref::System,
    );
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            let handle = open_argus_window(host, cx);
            spawn_ticker(handle, cx);
        });
}

fn spawn_ticker(window: WindowHandle<Desktop>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        Timer::after(UI_TICK).await;
        let ok = window
            .update(cx, |desktop, win, cx| {
                if let Some(op) = desktop.state.pending_window_op.take() {
                    match op {
                        crate::state::WindowOp::Close => {
                            desktop.state.persist_session();
                            win.remove_window();
                            return;
                        }
                        crate::state::WindowOp::Minimize => win.minimize_window(),
                        crate::state::WindowOp::Zoom => win.zoom_window(),
                    }
                }
                desktop.state.apply_host_tick();
                cx.notify();
            })
            .is_ok();
        if !ok {
            break;
        }
    })
    .detach();
}
