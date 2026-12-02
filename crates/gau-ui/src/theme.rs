//! 主题：Argus `token` / `theme.json`（默认 light）。
//!
//! 色值用本地 [`Rgba`]；Windows 窗口层再转成 gpui 颜色。

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
            Self::System => Self::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub fn to_u32(self) -> u32 {
        let r = (self.r.clamp(0., 1.) * 255.) as u32;
        let g = (self.g.clamp(0., 1.) * 255.) as u32;
        let b = (self.b.clamp(0., 1.) * 255.) as u32;
        (r << 16) | (g << 8) | b
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub ink: Rgba,
    pub ink_2: Rgba,
    pub ink_3: Rgba,
    pub window_bg: Rgba,
    pub layer: Rgba,
    pub layer_strong: Rgba,
    pub hover: Rgba,
    pub stroke: Rgba,
    pub stroke_strong: Rgba,
    pub control: Rgba,
    pub selected: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
    pub control_edge: Rgba,
}

impl Palette {
    pub fn light() -> Self {
        Self::from_mode(false)
    }

    pub fn dark() -> Self {
        Self::from_mode(true)
    }

    fn from_mode(dark: bool) -> Self {
        let accent = token("accent", dark);
        Self {
            accent,
            on_accent: token("on-accent", dark),
            ink: token("ink", dark),
            ink_2: token("ink-2", dark),
            ink_3: token("ink-3", dark),
            window_bg: token("window-bg", dark),
            layer: token("layer", dark),
            layer_strong: token("layer-strong", dark),
            hover: token("hover", dark),
            stroke: token("stroke", dark),
            stroke_strong: token("stroke-strong", dark),
            control: token("control", dark),
            selected: with_alpha(accent, 0.15),
            danger: token("danger", dark),
            warning: token("io", dark),
            control_edge: remainder(token("stroke", dark), token("stroke-strong", dark)),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        cached_palette(mode)
    }

    pub fn dark_contrast_ok(self) -> bool {
        self.ink.r + self.ink.g + self.ink.b
            > self.window_bg.r + self.window_bg.g + self.window_bg.b
            && self.stroke.a > 0.0
            && self.layer_strong.a > 0.0
            && self.stroke_strong.a > self.stroke.a
            && self.control_edge.a > 0.0
    }
}

fn remainder(under: Rgba, over: Rgba) -> Rgba {
    Rgba {
        a: 1. - (1. - over.a) / (1. - under.a).max(1e-6),
        ..over
    }
}

fn with_alpha(c: Rgba, a: f32) -> Rgba {
    Rgba { a, ..c }
}

pub fn parse_color(css: &str) -> Rgba {
    if let Some(hex) = css.strip_prefix('#') {
        let n = u32::from_str_radix(hex, 16).expect("theme hex color");
        return Rgba {
            r: ((n >> 16) & 0xff) as f32 / 255.,
            g: ((n >> 8) & 0xff) as f32 / 255.,
            b: (n & 0xff) as f32 / 255.,
            a: 1.,
        };
    }
    let components = css
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        .expect("theme RGB color")
        .split_whitespace()
        .filter(|p| *p != "/")
        .map(|p| p.parse::<f32>().expect("theme color component"))
        .collect::<Vec<_>>();
    Rgba {
        r: components[0] / 255.,
        g: components[1] / 255.,
        b: components[2] / 255.,
        a: components.get(3).copied().unwrap_or(1.),
    }
}

pub fn token(name: &str, dark: bool) -> Rgba {
    let design = design();
    let css = design[if dark { "dark" } else { "light" }][name]
        .as_str()
        .or_else(|| design["light"][name].as_str())
        .unwrap_or_else(|| panic!("theme token: {name}"));
    parse_color(css)
}

pub mod radius {
    pub const CONTROL: f32 = 4.;
    pub const CARD: f32 = 6.;
    pub const LG: f32 = 8.;
    pub const FLYOUT: f32 = 8.;
}

/// 线程本地 Palette 缓存（Argus T1：避免每帧重解析 theme.json）。
fn cached_palette(mode: ThemeMode) -> Palette {
    use std::cell::Cell;
    thread_local! {
        static MODE: Cell<Option<ThemeMode>> = const { Cell::new(None) };
        static LIGHT: Cell<Option<Palette>> = const { Cell::new(None) };
        static DARK: Cell<Option<Palette>> = const { Cell::new(None) };
    }
    let resolved = match mode {
        ThemeMode::Dark => ThemeMode::Dark,
        ThemeMode::Light | ThemeMode::System => ThemeMode::Light,
    };
    MODE.with(|m| {
        if m.get() != Some(resolved) {
            m.set(Some(resolved));
        }
    });
    match resolved {
        ThemeMode::Dark => DARK.with(|c| {
            if let Some(p) = c.get() {
                p
            } else {
                let p = Palette::from_mode(true);
                c.set(Some(p));
                p
            }
        }),
        _ => LIGHT.with(|c| {
            if let Some(p) = c.get() {
                p
            } else {
                let p = Palette::from_mode(false);
                c.set(Some(p));
                p
            }
        }),
    }
}

pub mod control {
    pub const HEIGHT: f32 = 32.;
    pub const HEIGHT_SMALL: f32 = 24.;
    pub const PAD_X: f32 = 12.;
    pub const PAD_X_SMALL: f32 = 8.;
}

pub const NAV_RAIL_WIDTH: f32 = 176.;

pub fn design() -> &'static Value {
    static DESIGN: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DESIGN.get_or_init(|| {
        serde_json::from_str(include_str!("../../../resources/theme.json"))
            .expect("product theme.json")
    })
}

pub fn dimension_f32(key: &str) -> f32 {
    design()["layout"][key]
        .as_f64()
        .unwrap_or_else(|| panic!("missing layout token: {key}")) as f32
}

pub fn font_size() -> f32 {
    design()["fontSize"].as_f64().unwrap_or(13.) as f32
}

pub fn line_height_factor() -> f32 {
    design()["lineHeight"].as_f64().unwrap_or(1.4) as f32
}

pub fn font_sans() -> &'static str {
    design()["fonts"]["sans"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("Segoe UI Variable Text")
}

pub fn font_mono() -> &'static str {
    design()["fonts"]["mono"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("Cascadia Mono")
}

pub fn nav_rail_width_f32() -> f32 {
    NAV_RAIL_WIDTH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_differ_on_accent() {
        assert_ne!(Palette::light().accent, Palette::dark().accent);
        assert_eq!(Palette::light().window_bg, parse_color("#f3f3f3"));
    }

    #[test]
    fn default_mode_is_light() {
        assert_eq!(ThemeMode::default(), ThemeMode::Light);
    }

    #[test]
    fn dark_palette_keeps_contrast() {
        assert!(Palette::dark().dark_contrast_ok());
    }

    #[test]
    fn layout_dimensions_match_theme_json() {
        assert_eq!(dimension_f32("unit"), 16.);
        assert_eq!(dimension_f32("toolbarHeight"), 48.);
        assert_eq!(dimension_f32("resultRowHeight"), 18.);
        assert_eq!(dimension_f32("resultHeaderHeight"), 22.);
        assert_eq!(font_size(), 13.);
        assert_eq!(radius::CONTROL, 4.);
        assert_eq!(radius::FLYOUT, 8.);
    }

    #[test]
    fn result_rows_are_everything_dense() {
        // voidtools forum: dense ~15–18px; keep ≤20 for Everything-like density.
        assert!(dimension_f32("resultRowHeight") <= 20.);
        assert!(dimension_f32("resultRowHeight") >= 15.);
    }

    #[test]
    fn palette_cache_stable_per_thread() {
        let a = Palette::for_mode(ThemeMode::Light);
        let b = Palette::for_mode(ThemeMode::Light);
        assert_eq!(a.accent, b.accent);
        assert_eq!(a.window_bg, b.window_bg);
    }
}
