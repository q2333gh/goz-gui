//! 无障碍文字上报（Argus a11y：选中行 / 状态 / 对话框读屏串）。

use crate::nav::Page;

#[derive(Debug, Clone, Default)]
pub struct A11yAnnouncer {
    pub last_announcement: String,
    history: Vec<String>,
}

impl A11yAnnouncer {
    pub fn announce(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() || text == self.last_announcement {
            return;
        }
        self.last_announcement = text.clone();
        self.history.push(text);
        if self.history.len() > 64 {
            let drain = self.history.len() - 64;
            self.history.drain(0..drain);
        }
    }

    pub fn announce_page(&mut self, page: Page, zh: bool) {
        let label = if zh { page.label_zh() } else { page.label() };
        self.announce(format!("{label}"));
    }

    pub fn announce_selection(&mut self, name: &str, path: &str, index: usize, total: usize) {
        self.announce(format!("{name}, {path}, {} of {total}", index + 1));
    }

    pub fn announce_matches(&mut self, count: u64, zh: bool) {
        if zh {
            self.announce(format!("{count} 个对象"));
        } else {
            self.announce(format!("{count} objects"));
        }
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_identical() {
        let mut a = A11yAnnouncer::default();
        a.announce("hello");
        a.announce("hello");
        assert_eq!(a.history().len(), 1);
        a.announce_page(Page::Settings, true);
        assert_eq!(a.last_announcement, "设置");
    }
}
