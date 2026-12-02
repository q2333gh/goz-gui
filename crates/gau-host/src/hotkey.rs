//! 全局热键偏好（Argus hotkey / Everything 习性）。
//! Windows 注册在 shell/view；此处只存配置与解析。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub id: String,
    pub modifiers: Vec<String>,
    pub key: String,
    pub enabled: bool,
}

impl HotkeyBinding {
    pub fn show_window_default() -> Self {
        Self {
            id: "show_window".into(),
            modifiers: vec!["ctrl".into(), "alt".into()],
            key: "Space".into(),
            enabled: true,
        }
    }

    pub fn chord_display(&self) -> String {
        let mut parts = self.modifiers.clone();
        parts.push(self.key.clone());
        parts.join("+")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub bindings: Vec<HotkeyBinding>,
}

impl HotkeyConfig {
    pub fn with_defaults() -> Self {
        Self {
            bindings: vec![HotkeyBinding::show_window_default()],
        }
    }

    pub fn enabled_chords(&self) -> Vec<(String, String)> {
        self.bindings
            .iter()
            .filter(|b| b.enabled)
            .map(|b| (b.id.clone(), b.chord_display()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_show_chord() {
        let cfg = HotkeyConfig::with_defaults();
        let chords = cfg.enabled_chords();
        assert_eq!(chords[0].0, "show_window");
        assert!(chords[0].1.to_ascii_lowercase().contains("space"));
    }
}
