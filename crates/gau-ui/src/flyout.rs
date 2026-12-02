//! 菜单 / 浮层：Argus 规范 —— **关投影**，仅用描边 + 层色。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlyoutKind {
    #[default]
    Menu,
    Context,
    Tip,
}

#[derive(Debug, Clone)]
pub struct FlyoutStyle {
    pub kind: FlyoutKind,
    /// 永远 false：Argus F1。
    pub drop_shadow: bool,
    pub radius: f32,
    pub border: bool,
}

impl Default for FlyoutStyle {
    fn default() -> Self {
        Self {
            kind: FlyoutKind::Menu,
            drop_shadow: false,
            radius: 8.0, // theme radius::FLYOUT
            border: true,
        }
    }
}

impl FlyoutStyle {
    pub fn menu() -> Self {
        Self {
            kind: FlyoutKind::Menu,
            ..Self::default()
        }
    }

    pub fn tip() -> Self {
        Self {
            kind: FlyoutKind::Tip,
            radius: 6.0,
            ..Self::default()
        }
    }

    pub fn assert_no_shadow(&self) {
        debug_assert!(!self.drop_shadow, "Argus flyouts must not cast shadows");
    }
}

#[derive(Debug, Clone, Default)]
pub struct FlyoutHost {
    pub open: bool,
    pub style: FlyoutStyle,
    pub anchor_label: String,
}

impl FlyoutHost {
    pub fn open_menu(&mut self, label: impl Into<String>) {
        self.open = true;
        self.style = FlyoutStyle::menu();
        self.style.assert_no_shadow();
        self.anchor_label = label.into();
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.anchor_label.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_never_shadow() {
        let s = FlyoutStyle::menu();
        assert!(!s.drop_shadow);
        let mut h = FlyoutHost::default();
        h.open_menu("theme");
        assert!(h.open);
        assert!(!h.style.drop_shadow);
    }
}
