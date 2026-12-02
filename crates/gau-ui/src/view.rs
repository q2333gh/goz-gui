//! Windows GPUI Desktop 渲染（Argus 控件面 + 分层区域）。

use gau_host::{format_size, SortColumn, UI_TICK};
use gpui::{
    div, prelude::*, px, rgb, svg, App, Application, Bounds, Context, InteractiveElement,
    IntoElement, ParentElement, SharedString, Styled, Timer, Window, WindowBounds, WindowHandle,
    WindowOptions,
};

use crate::assets::Assets;
use crate::nav::Page;
use crate::regions::RegionKind;
use crate::state::AppState;
use crate::theme::{
    control, dimension_f32, font_mono, font_sans, font_size, nav_rail_width_f32, radius, Palette,
    Rgba, ThemeMode,
};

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
}

impl Desktop {
    pub fn new(host: gau_host::Host) -> Self {
        Self {
            state: AppState::new(host),
        }
    }
}

impl Render for Desktop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_mode(self.state.theme);
        div()
            .id("desktop")
            .flex()
            .flex_col()
            .size_full()
            .bg(gpui_rgba(p.window_bg))
            .text_color(gpui_rgba(p.ink))
            .text_size(px(font_size()))
            .font_family(font_sans())
            .child(self.render_toolbar(p, cx))
            .child(
                div()
                    .id("body")
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.render_nav(p, cx))
                    .child(self.render_main(p, cx)),
            )
            .child(self.render_status(p))
    }
}

impl Desktop {
    fn render_toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.state.draft_query.clone();
        div()
            .id("toolbar")
            .h(px(dimension_f32("toolbarHeight")))
            .w_full()
            .flex()
            .items_center()
            .px(px(12.))
            .gap(px(10.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui_rgba(p.accent))
                    .child("goz"),
            )
            .child(
                div()
                    .id("search-box")
                    .relative()
                    .flex_1()
                    .h(px(control::HEIGHT))
                    .px(px(control::PAD_X))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.control))
                    .border_1()
                    .border_color(gpui_rgba(p.stroke))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .text_color(gpui_rgba(if q.is_empty() { p.ink_3 } else { p.ink }))
                            .child(if q.is_empty() {
                                SharedString::from(if self.state.zh {
                                    "输入关键字，即时搜索…"
                                } else {
                                    "Type to search instantly…"
                                })
                            } else {
                                SharedString::from(q)
                            }),
                    )
                    .child(control_edge(&p))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            let next = if this.state.draft_query.is_empty() {
                                "theme"
                            } else if this.state.draft_query == "theme" {
                                "regions"
                            } else {
                                ""
                            };
                            this.state.submit_query(next);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id("theme-btn")
                    .h(px(control::HEIGHT_SMALL))
                    .px(px(control::PAD_X_SMALL))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.control))
                    .border_1()
                    .border_color(gpui_rgba(p.stroke))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(gpui_rgba(p.ink_2))
                    .child(self.state.theme.as_str())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.cycle_theme();
                            cx.notify();
                        }),
                    ),
            )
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
            let active = self.state.page == page;
            let label = if self.state.zh {
                page.label_zh()
            } else {
                page.label()
            };
            let item = div()
                .id(page.id())
                .h(px(36.))
                .w_full()
                .px(px(10.))
                .rounded(px(radius::CARD))
                .flex()
                .items_center()
                .gap(px(10.))
                .bg(gpui_rgba(if active { p.selected } else { p.layer }))
                .text_color(gpui_rgba(if active { p.accent } else { p.ink }))
                .hover(|s| s.bg(gpui_rgba(p.hover)))
                .child(
                    svg()
                        .path(page.icon_path())
                        .size(px(16.))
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
        div()
            .id("main")
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(match self.state.page {
                Page::Search => self.render_results(p, cx).into_any_element(),
                Page::Settings => self.render_settings(p, cx).into_any_element(),
                other => div()
                    .id("placeholder")
                    .flex_1()
                    .p(px(24.))
                    .child(format!(
                        "{} — M1 placeholder (Everything parity in later milestones)",
                        other.id()
                    ))
                    .into_any_element(),
            })
    }

    fn render_results(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.state.snapshot.results.len();
        let win = self.state.results_table.window(total);
        let mut body = div().id("results").flex_1().flex().flex_col().min_h(px(0.));

        body = body.child(self.render_header_row(p, cx));

        let mut list = div()
            .id("result-rows")
            .flex_1()
            .flex()
            .flex_col()
            .overflow_hidden();

        for idx in win.first..win.end() {
            if let Some(row) = self.state.snapshot.results.get(idx) {
                let selected = self.state.selected == Some(idx);
                let name = row.name.clone();
                let path = row.path.clone();
                let size = if row.is_dir {
                    String::new()
                } else {
                    format_size(row.size)
                };
                let glyph = if row.is_dir { "DIR" } else { "FILE" };
                list = list.child(
                    div()
                        .id(("row", idx))
                        .h(px(self.state.results_table.row_height))
                        .w_full()
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .bg(gpui_rgba(if selected { p.selected } else { p.window_bg }))
                        .hover(|s| s.bg(gpui_rgba(p.hover)))
                        .border_b_1()
                        .border_color(gpui_rgba(p.stroke))
                        .child(
                            div()
                                .w(px(36.))
                                .text_size(px(10.))
                                .text_color(gpui_rgba(p.ink_3))
                                .child(glyph),
                        )
                        .child(div().w(px(220.)).child(name))
                        .child(
                            div()
                                .flex_1()
                                .text_color(gpui_rgba(p.ink_2))
                                .overflow_hidden()
                                .child(path),
                        )
                        .child(
                            div()
                                .w(px(88.))
                                .text_color(gpui_rgba(p.ink_2))
                                .font_family(font_mono())
                                .child(size),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.state.selected = Some(idx);
                                this.state
                                    .regions
                                    .invalidate(RegionKind::TableBody, "select");
                                cx.notify();
                            }),
                        ),
                );
            }
        }

        body.child(list)
            .on_scroll_wheel(cx.listener(|this, ev, _, cx| {
                let dy = ev.delta.pixel_delta(px(1.)).y.0;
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
        div()
            .id("col-header")
            .h(px(32.))
            .w_full()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(gpui_rgba(p.layer_strong))
            .border_b_1()
            .border_color(gpui_rgba(p.stroke_strong))
            .text_size(px(12.))
            .text_color(gpui_rgba(p.ink_2))
            .child(div().w(px(36.)))
            .child(
                div()
                    .id("h-name")
                    .w(px(220.))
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
                    .w(px(88.))
                    .child(format!("Size{}", mark(SortColumn::Size)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.state.set_sort(SortColumn::Size);
                            cx.notify();
                        }),
                    ),
            )
    }

    fn render_settings(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(if self.state.zh { "设置" } else { "Settings" }),
            )
            .child(
                div()
                    .text_color(gpui_rgba(p.ink_2))
                    .child(format!(
                        "Theme: {} · Source: {} · {}",
                        self.state.theme.as_str(),
                        self.state.snapshot.configured_source.as_str(),
                        self.state.snapshot.source_detail
                    )),
            )
            .child(
                div()
                    .id("cycle-theme")
                    .h(px(control::HEIGHT))
                    .px(px(control::PAD_X))
                    .rounded(px(radius::CONTROL))
                    .bg(gpui_rgba(p.control))
                    .border_1()
                    .border_color(gpui_rgba(p.stroke))
                    .flex()
                    .items_center()
                    .child(if self.state.zh {
                        "循环主题 light → dark → system"
                    } else {
                        "Cycle theme light → dark → system"
                    })
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.state.cycle_theme();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_color(gpui_rgba(p.ink_3))
                    .text_size(px(12.))
                    .child(
                        "Win32 Everything-parity UI archived under legacy/. GPUI Argus rewrite is the UI SoT.",
                    ),
            )
    }

    fn render_status(&self, p: Palette) -> impl IntoElement {
        div()
            .id("status")
            .h(px(28.))
            .w_full()
            .px(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .bg(gpui_rgba(p.layer))
            .border_t_1()
            .border_color(gpui_rgba(p.stroke))
            .text_size(px(12.))
            .text_color(gpui_rgba(p.ink_2))
            .child(format!("{} objects", self.state.snapshot.match_count))
            .child(SharedString::from(self.state.status.clone()))
    }
}

pub fn run_gpui_app(host: gau_host::Host) {
    let _ = (rgb(0x0067c0), ThemeMode::Light); // keep theme import warm for compile checks
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, gpui::size(px(1100.), px(720.)), cx);
            let handle = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        titlebar: Some(gpui::TitlebarOptions {
                            title: Some("goz · Argus UI".into()),
                            appears_transparent: false,
                            traffic_light_position: None,
                        }),
                        ..Default::default()
                    },
                    move |window, cx| {
                        window.set_rem_size(px(dimension_f32("unit")));
                        cx.new(|_cx| Desktop::new(host.clone()))
                    },
                )
                .expect("open window");
            spawn_ticker(handle, cx);
        });
}

fn spawn_ticker(window: WindowHandle<Desktop>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        Timer::after(UI_TICK).await;
        let ok = window
            .update(cx, |desktop, _win, cx| {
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
