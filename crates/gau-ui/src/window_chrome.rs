//! 窗口材质 / 不透明策略（对齐 Argus window.md：Mica → 不透明回退）。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackdropKind {
    /// Win11 22H2+ Mica；失败回退 Opaque。
    #[default]
    Mica,
    /// 强制不透明窗口底（`--opaque-window`）。
    Opaque,
}

impl BackdropKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mica => "mica",
            Self::Opaque => "opaque",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mica" | "system" => Some(Self::Mica),
            "opaque" | "solid" => Some(Self::Opaque),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WindowChrome {
    pub backdrop: BackdropKind,
    pub content_zoom: f32,
    pub follow_system_accent: bool,
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            backdrop: BackdropKind::Mica,
            content_zoom: 1.0,
            follow_system_accent: true,
        }
    }
}

impl WindowChrome {
    pub fn set_zoom(&mut self, zoom: f32) {
        self.content_zoom = zoom.clamp(0.75, 1.5);
    }

    /// Argus：窄窗按宽度降级；此处给阈值阈值供布局使用。
    pub fn compact_level(client_width: f32) -> u8 {
        if client_width < 720.0 {
            2
        } else if client_width < 960.0 {
            1
        } else {
            0
        }
    }

    /// 实际应用的材质：探测失败时 Mica→Opaque。
    pub fn effective_backdrop(&self, mica_supported: bool) -> BackdropKind {
        match self.backdrop {
            BackdropKind::Mica if mica_supported => BackdropKind::Mica,
            _ => BackdropKind::Opaque,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_falls_back_when_unsupported() {
        let chrome = WindowChrome::default();
        assert_eq!(chrome.effective_backdrop(false), BackdropKind::Opaque);
        assert_eq!(chrome.effective_backdrop(true), BackdropKind::Mica);
    }

    #[test]
    fn compact_levels() {
        assert_eq!(WindowChrome::compact_level(600.0), 2);
        assert_eq!(WindowChrome::compact_level(800.0), 1);
        assert_eq!(WindowChrome::compact_level(1200.0), 0);
    }
}
