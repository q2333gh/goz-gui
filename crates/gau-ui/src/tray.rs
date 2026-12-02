//! 托盘语义（对齐 Argus / CVAU tray）：显隐、退出；Windows 实装挂接 view。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Hide,
    Quit,
    ToggleWindow,
}

#[derive(Debug, Clone, Default)]
pub struct TrayState {
    pub attached: bool,
    pub hwnd: Option<isize>,
    pub exit_requested: bool,
    pub hidden_to_tray: bool,
}

impl TrayState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_hwnd(&mut self, hwnd: isize) {
        self.hwnd = Some(hwnd);
    }

    pub fn apply(&mut self, action: TrayAction) {
        match action {
            TrayAction::Show => self.hidden_to_tray = false,
            TrayAction::Hide => self.hidden_to_tray = true,
            TrayAction::ToggleWindow => self.hidden_to_tray = !self.hidden_to_tray,
            TrayAction::Quit => self.exit_requested = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_sets_flag() {
        let mut t = TrayState::new();
        t.apply(TrayAction::Hide);
        assert!(t.hidden_to_tray);
        t.apply(TrayAction::Quit);
        assert!(t.exit_requested);
    }
}
