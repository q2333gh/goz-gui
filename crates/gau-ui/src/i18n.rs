//! 基础 i18n：`zh-CN` / `en`，跟随系统或 Settings。
//!
//! 目录：`locales/*.json`（编译期嵌入）。缺键回退 en。

use std::collections::HashMap;
use std::sync::OnceLock;

/// 用户偏好（落盘）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalePref {
    #[default]
    System,
    ZhCn,
    En,
}

impl LocalePref {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::ZhCn => "zh-CN",
            Self::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "system" | "auto" => Some(Self::System),
            "zh-CN" | "zh" | "zh_CN" | "zh-Hans" => Some(Self::ZhCn),
            "en" | "en-US" | "en_US" => Some(Self::En),
            _ => None,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::ZhCn,
            Self::ZhCn => Self::En,
            Self::En => Self::System,
        }
    }

    pub fn resolve(self) -> Locale {
        match self {
            Self::ZhCn => Locale::ZhCn,
            Self::En => Locale::En,
            Self::System => system_locale(),
        }
    }
}

/// 解析后的界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    ZhCn,
    En,
}

impl Locale {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::En => "en",
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        let t = tag.trim().to_ascii_lowercase();
        if t == "zh" || t.starts_with("zh-") || t.starts_with("zh_") {
            Self::ZhCn
        } else {
            Self::En
        }
    }
}

/// Windows UI 语言；非 Windows / 探测失败 → en。
pub fn system_locale() -> Locale {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let id = unsafe { GetUserDefaultUILanguage() };
        if id & 0x3ff == 0x04 {
            return Locale::ZhCn;
        }
        Locale::En
    }
    #[cfg(not(windows))]
    {
        if let Ok(lang) = std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")) {
            return Locale::from_tag(&lang);
        }
        Locale::En
    }
}

fn catalog(locale: Locale) -> &'static HashMap<&'static str, &'static str> {
    static ZH: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static EN: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    match locale {
        Locale::ZhCn => ZH.get_or_init(|| parse_flat(include_str!("../../../locales/zh-CN.json"))),
        Locale::En => EN.get_or_init(|| parse_flat(include_str!("../../../locales/en.json"))),
    }
}

fn parse_flat(json: &str) -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    if let Ok(v) = serde_json::from_str::<HashMap<String, String>>(json) {
        for (k, val) in v {
            let k: &'static str = Box::leak(k.into_boxed_str());
            let val: &'static str = Box::leak(val.into_boxed_str());
            map.insert(k, val);
        }
    }
    map
}

/// 查键；缺则回退 en，再缺则返回 key。
pub fn t(locale: Locale, key: &str) -> &'static str {
    if let Some(v) = catalog(locale).get(key) {
        return v;
    }
    if locale != Locale::En {
        if let Some(v) = catalog(Locale::En).get(key) {
            return v;
        }
    }
    Box::leak(key.to_string().into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zh_and_en_nav_labels() {
        assert_eq!(t(Locale::ZhCn, "nav.search"), "搜索");
        assert_eq!(t(Locale::En, "nav.search"), "Search");
        assert_eq!(t(Locale::ZhCn, "nav.settings"), "设置");
    }

    #[test]
    fn pref_parse_and_cycle() {
        assert_eq!(LocalePref::parse("zh-CN"), Some(LocalePref::ZhCn));
        assert_eq!(LocalePref::parse("en-US"), Some(LocalePref::En));
        assert_eq!(LocalePref::System.cycle(), LocalePref::ZhCn);
    }

    #[test]
    fn locale_pref_roundtrip_and_cycle_period() {
        for pref in [LocalePref::System, LocalePref::ZhCn, LocalePref::En] {
            assert_eq!(LocalePref::parse(pref.as_str()), Some(pref));
        }
        let mut p = LocalePref::System;
        for _ in 0..3 {
            p = p.cycle();
        }
        assert_eq!(p, LocalePref::System);
    }

    #[test]
    fn zh_falls_back_to_en_catalog() {
        assert_eq!(t(Locale::En, "__test.en_only"), "EN_ONLY");
        assert_eq!(t(Locale::ZhCn, "__test.en_only"), "EN_ONLY");
    }

    #[test]
    fn locale_catalog_key_parity() {
        let zh = catalog(Locale::ZhCn);
        let en = catalog(Locale::En);
        for k in zh.keys() {
            if k.starts_with("__test.") {
                continue;
            }
            assert!(en.contains_key(k), "en missing key {k}");
        }
        for k in en.keys() {
            if k.starts_with("__test.") {
                continue;
            }
            assert!(zh.contains_key(k), "zh-CN missing key {k}");
        }
    }
}
