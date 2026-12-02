//! 页切 / 对话框 presence（对齐 Argus t-slow 进入）。

use std::time::Instant;

use crate::motion::page_transition;
use crate::nav::Page;

#[derive(Debug, Clone)]
pub struct PagePresence {
    pub page: Page,
    started: Instant,
}

impl PagePresence {
    pub fn enter(page: Page) -> Self {
        Self {
            page,
            started: Instant::now(),
        }
    }

    /// 0..=1 ease-out 进度。
    pub fn progress(&self) -> f32 {
        let dur = page_transition().as_secs_f32().max(0.001);
        let t = (self.started.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0);
        // ease-out cubic
        1.0 - (1.0 - t).powi(3)
    }

    pub fn done(&self) -> bool {
        self.progress() >= 0.999
    }
}

#[derive(Debug, Clone)]
pub struct PresenceController {
    pub current: PagePresence,
}

impl Default for PresenceController {
    fn default() -> Self {
        Self {
            current: PagePresence::enter(Page::Search),
        }
    }
}

impl PresenceController {
    pub fn navigate(&mut self, page: Page) {
        if self.current.page != page {
            self.current = PagePresence::enter(page);
        }
    }

    pub fn opacity(&self) -> f32 {
        0.85 + 0.15 * self.current.progress()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn progress_reaches_one() {
        let p = PagePresence::enter(Page::Folders);
        assert!(p.progress() < 1.0);
        thread::sleep(page_transition() + Duration::from_millis(30));
        assert!(p.done());
    }
}
