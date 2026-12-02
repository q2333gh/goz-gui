//! 搜索输入缓冲（Argus `widgets::input` 语义的无窗/可测实现）。
//!
//! Windows GPUI 层把按键灌入此缓冲；headless 用 API 模拟键入。

#[derive(Debug, Clone, Default)]
pub struct SearchInput {
    pub text: String,
    pub cursor: usize,
    pub focused: bool,
    pub compose: String,
}

impl SearchInput {
    pub fn new() -> Self {
        Self {
            focused: true,
            ..Self::default()
        }
    }

    pub fn set_text(&mut self, s: impl Into<String>) {
        self.text = s.into();
        self.cursor = self.text.len();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.compose.clear();
    }

    pub fn insert_char(&mut self, ch: char) {
        if !self.focused {
            return;
        }
        self.text.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    pub fn insert_str(&mut self, s: &str) {
        if !self.focused {
            return;
        }
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
    }

    pub fn backspace(&mut self) {
        if !self.focused || self.cursor == 0 {
            return;
        }
        let prev = self.text[..self.cursor]
            .chars()
            .next_back()
            .map(|c| c.len_utf8())
            .unwrap_or(0);
        let start = self.cursor - prev;
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
    }

    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.text.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_and_backspace() {
        let mut i = SearchInput::new();
        i.insert_str("theme");
        assert_eq!(i.text, "theme");
        i.backspace();
        assert_eq!(i.text, "them");
        i.move_home();
        i.insert_char('x');
        assert_eq!(i.text, "xthem");
    }
}
