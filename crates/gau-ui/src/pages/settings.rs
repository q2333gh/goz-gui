//! Settings 模型：theme / locale / data_source / hotkey_enabled。

use std::path::Path;

use gau_host::{hotkey::HotkeyConfig, DataSourceKind};
use serde::{Deserialize, Serialize};

use crate::i18n::LocalePref;
use crate::theme::ThemeMode;

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsModel {
    pub theme: ThemeMode,
    pub locale: LocalePref,
    pub data_source: DataSourceKind,
    pub hotkey_enabled: bool,
    pub hotkeys: HotkeyConfig,
}

impl Default for SettingsModel {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            locale: LocalePref::System,
            data_source: DataSourceKind::Auto,
            hotkey_enabled: true,
            hotkeys: HotkeyConfig::with_defaults(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SettingsWire {
    theme: Option<String>,
    locale: Option<String>,
    data_source: Option<String>,
    hotkey_enabled: Option<bool>,
    #[serde(default)]
    hotkeys: HotkeyConfig,
}

impl SettingsModel {
    pub fn from_host_config(
        theme: &str,
        locale: &str,
        data_source: DataSourceKind,
        hotkey_enabled: bool,
    ) -> Self {
        Self {
            theme: ThemeMode::parse(theme).unwrap_or(ThemeMode::Light),
            locale: LocalePref::parse(locale).unwrap_or_default(),
            data_source,
            hotkey_enabled,
            hotkeys: HotkeyConfig::with_defaults(),
        }
    }

    pub fn load_json(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let wire: SettingsWire = serde_json::from_str(&text).unwrap_or_default();
        Self::from_wire(wire)
    }

    fn from_wire(wire: SettingsWire) -> Self {
        let mut s = Self::default();
        if let Some(t) = wire.theme.as_deref().and_then(ThemeMode::parse) {
            s.theme = t;
        }
        if let Some(l) = wire.locale.as_deref().and_then(LocalePref::parse) {
            s.locale = l;
        }
        if let Some(d) = wire.data_source.as_deref().and_then(DataSourceKind::parse) {
            s.data_source = d;
        }
        if let Some(h) = wire.hotkey_enabled {
            s.hotkey_enabled = h;
        }
        if !wire.hotkeys.bindings.is_empty() {
            s.hotkeys = wire.hotkeys;
        }
        s
    }

    fn to_wire(&self) -> SettingsWire {
        SettingsWire {
            theme: Some(self.theme.as_str().into()),
            locale: Some(self.locale.as_str().into()),
            data_source: Some(self.data_source.as_str().into()),
            hotkey_enabled: Some(self.hotkey_enabled),
            hotkeys: self.hotkeys.clone(),
        }
    }

    pub fn save_json(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.to_wire()).unwrap_or_else(|_| "{}".into());
        std::fs::write(path, text)
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.cycle();
    }

    pub fn cycle_locale(&mut self) {
        self.locale = self.locale.cycle();
    }

    pub fn cycle_data_source(&mut self) {
        self.data_source = match self.data_source {
            DataSourceKind::Auto => DataSourceKind::Gozd,
            DataSourceKind::Gozd => DataSourceKind::Stub,
            DataSourceKind::Stub => DataSourceKind::Auto,
        };
    }

    pub fn set_hotkey_enabled(&mut self, enabled: bool) {
        self.hotkey_enabled = enabled;
        for b in &mut self.hotkeys.bindings {
            b.enabled = enabled;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_source_and_hotkey() {
        let mut s = SettingsModel::default();
        assert_eq!(s.data_source, DataSourceKind::Auto);
        s.cycle_data_source();
        assert_eq!(s.data_source, DataSourceKind::Gozd);
        s.set_hotkey_enabled(false);
        assert!(!s.hotkey_enabled);
        assert!(s.hotkeys.bindings.iter().all(|b| !b.enabled));
    }

    #[test]
    fn json_roundtrip() {
        let dir = std::env::temp_dir().join("gau-ui-settings-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings-model.json");
        let s = SettingsModel {
            locale: LocalePref::ZhCn,
            theme: ThemeMode::Dark,
            ..Default::default()
        };
        s.save_json(&path).unwrap();
        let back = SettingsModel::load_json(&path);
        assert_eq!(back.locale, LocalePref::ZhCn);
        assert_eq!(back.theme, ThemeMode::Dark);
    }
}
