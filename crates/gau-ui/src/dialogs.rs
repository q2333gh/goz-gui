//! 对话框状态（Argus dialogs：确认 / 关于；无投影浮层由 flyout 承载）。

use std::time::Instant;

use crate::motion::page_transition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Confirm,
    About,
    HotkeyConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogRequest {
    pub kind: DialogKind,
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub cancel_label: String,
}

impl DialogRequest {
    pub fn about(zh: bool) -> Self {
        if zh {
            Self {
                kind: DialogKind::About,
                title: "关于 goz".into(),
                body: "goz · Argus UI\nNTFS 即时搜索前端".into(),
                confirm_label: "关闭".into(),
                cancel_label: String::new(),
            }
        } else {
            Self {
                kind: DialogKind::About,
                title: "About goz".into(),
                body: "goz · Argus UI\nInstant NTFS search frontend".into(),
                confirm_label: "Close".into(),
                cancel_label: String::new(),
            }
        }
    }

    pub fn confirm_delete(zh: bool, name: &str) -> Self {
        if zh {
            Self {
                kind: DialogKind::Confirm,
                title: "确认删除".into(),
                body: format!("删除「{name}」？"),
                confirm_label: "删除".into(),
                cancel_label: "取消".into(),
            }
        } else {
            Self {
                kind: DialogKind::Confirm,
                title: "Confirm delete".into(),
                body: format!("Delete “{name}”?"),
                confirm_label: "Delete".into(),
                cancel_label: "Cancel".into(),
            }
        }
    }

    pub fn info(title: impl Into<String>, body: impl Into<String>, zh: bool) -> Self {
        Self {
            kind: DialogKind::About,
            title: title.into(),
            body: body.into(),
            confirm_label: if zh { "关闭".into() } else { "Close".into() },
            cancel_label: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogOutcome {
    Confirmed,
    Cancelled,
    Dismissed,
}

#[derive(Debug, Clone, Default)]
pub struct DialogHost {
    pub open: Option<DialogRequest>,
    /// presence：打开时刻，用于 t-slow 淡入。
    opened_at: Option<Instant>,
    pub last_outcome: Option<DialogOutcome>,
}

impl DialogHost {
    pub fn show(&mut self, req: DialogRequest) {
        self.open = Some(req);
        self.opened_at = Some(Instant::now());
        self.last_outcome = None;
    }

    pub fn close(&mut self, outcome: DialogOutcome) {
        self.open = None;
        self.opened_at = None;
        self.last_outcome = Some(outcome);
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// 0..=1 进入进度（对齐 page_transition / t-slow）。
    pub fn presence(&self) -> f32 {
        let Some(t0) = self.opened_at else {
            return 0.0;
        };
        let dur = page_transition().as_secs_f32().max(0.001);
        (t0.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_and_confirm() {
        let mut d = DialogHost::default();
        d.show(DialogRequest::about(true));
        assert!(d.is_open());
        assert!(d.presence() >= 0.0);
        d.close(DialogOutcome::Confirmed);
        assert!(!d.is_open());
        assert_eq!(d.last_outcome, Some(DialogOutcome::Confirmed));
    }
}
