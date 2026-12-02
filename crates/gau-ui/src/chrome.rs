//! Everything / goz-gui 主窗 chrome：菜单、搜索选项、筛选、历史、视图模式、行菜单。

use std::path::Path;

/// 左侧停靠面板（Everything 式：与结果表并存，而非独占整页）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftDock {
    #[default]
    None,
    Folders,
    Filters,
    Bookmarks,
}

/// 结果视图模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResultsView {
    #[default]
    Details,
    Thumbnails,
}

/// 内置筛选（Everything Search 菜单 / 筛选栏）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinFilter {
    pub name: &'static str,
    pub search: &'static str,
}

pub const BUILTIN_FILTERS: &[BuiltinFilter] = &[
    BuiltinFilter {
        name: "Everything",
        search: "",
    },
    BuiltinFilter {
        name: "Audio",
        search: "ext:aac;ac3;aif;aiff;ape;flac;m4a;mp3;ogg;wav;wma",
    },
    BuiltinFilter {
        name: "Compressed",
        search: "ext:7z;cab;gz;rar;tar;zip",
    },
    BuiltinFilter {
        name: "Document",
        search: "ext:c;cpp;cs;css;csv;doc;docx;html;js;json;md;pdf;ppt;pptx;rs;txt;xls;xlsx;xml",
    },
    BuiltinFilter {
        name: "Executable",
        search: "ext:bat;cmd;exe;msi;ps1",
    },
    BuiltinFilter {
        name: "Folder",
        search: "folder:",
    },
    BuiltinFilter {
        name: "Image",
        search: "ext:bmp;gif;ico;jpeg;jpg;png;svg;tif;tiff;webp",
    },
    BuiltinFilter {
        name: "Video",
        search: "ext:avi;mkv;mov;mp4;mpeg;mpg;webm;wmv",
    },
];

/// 菜单栏顶级项。
pub const MENU_BAR: &[&str] = &[
    "File",
    "Edit",
    "Search",
    "View",
    "History",
    "Bookmarks",
    "Tools",
    "Help",
    "Index",
];

/// 结果右键菜单项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultAction {
    Open,
    OpenPath,
    CopyName,
    CopyFullPath,
    Properties,
}

impl ResultAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::OpenPath => "Open Path",
            Self::CopyName => "Copy Name",
            Self::CopyFullPath => "Copy Full Path",
            Self::Properties => "Properties",
        }
    }

    pub fn all() -> &'static [ResultAction] {
        &[
            Self::Open,
            Self::OpenPath,
            Self::CopyName,
            Self::CopyFullPath,
            Self::Properties,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct SearchChrome {
    pub match_case: bool,
    pub match_path: bool,
    pub filter_idx: usize,
    pub history: Vec<String>,
    pub history_pos: Option<usize>,
    pub left_dock: LeftDock,
    pub results_view: ResultsView,
    pub context_row: Option<usize>,
    pub menu_open: Option<&'static str>,
    pub show_filter_bar: bool,
    pub show_preview: bool,
    pub show_status_bar: bool,
    pub clipboard: String,
    pub last_action: String,
}

impl Default for SearchChrome {
    fn default() -> Self {
        Self {
            match_case: false,
            match_path: false,
            filter_idx: 0,
            history: Vec::new(),
            history_pos: None,
            left_dock: LeftDock::None,
            results_view: ResultsView::Details,
            context_row: None,
            menu_open: None,
            show_filter_bar: true,
            show_preview: true,
            show_status_bar: true,
            clipboard: String::new(),
            last_action: String::new(),
        }
    }
}

impl SearchChrome {
    pub fn active_filter(&self) -> BuiltinFilter {
        BUILTIN_FILTERS
            .get(self.filter_idx)
            .copied()
            .unwrap_or(BUILTIN_FILTERS[0])
    }

    pub fn cycle_filter(&mut self, forward: bool) {
        let n = BUILTIN_FILTERS.len();
        if n == 0 {
            return;
        }
        self.filter_idx = if forward {
            (self.filter_idx + 1) % n
        } else {
            (self.filter_idx + n - 1) % n
        };
    }

    pub fn push_history(&mut self, q: &str) {
        let q = q.trim();
        if q.is_empty() {
            return;
        }
        if self.history.first().is_some_and(|h| h == q) {
            return;
        }
        self.history.retain(|h| h != q);
        self.history.insert(0, q.to_string());
        if self.history.len() > 64 {
            self.history.truncate(64);
        }
        self.history_pos = Some(0);
    }

    pub fn history_back(&mut self) -> Option<&str> {
        let len = self.history.len();
        if len == 0 {
            return None;
        }
        let pos = self.history_pos.unwrap_or(0).saturating_add(1).min(len - 1);
        self.history_pos = Some(pos);
        self.history.get(pos).map(String::as_str)
    }

    pub fn history_forward(&mut self) -> Option<&str> {
        let pos = self.history_pos?;
        if pos == 0 {
            return self.history.first().map(String::as_str);
        }
        let pos = pos - 1;
        self.history_pos = Some(pos);
        self.history.get(pos).map(String::as_str)
    }

    pub fn compose_query(&self, user: &str) -> String {
        let f = self.active_filter().search;
        let user = user.trim();
        if f.is_empty() {
            user.to_string()
        } else if user.is_empty() {
            f.to_string()
        } else {
            format!("{f} {user}")
        }
    }

    pub fn toggle_menu(&mut self, name: &'static str) {
        self.menu_open = if self.menu_open == Some(name) {
            None
        } else {
            Some(name)
        };
    }

    pub fn close_menus(&mut self) {
        self.menu_open = None;
        self.context_row = None;
    }
}

/// 打开结果 / 所在路径（Windows 用 explorer；其它平台返回提示串）。
pub fn activate_path(path: &str, open_containing: bool) -> String {
    let p = Path::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new("explorer");
        if open_containing {
            if let Some(parent) = p.parent() {
                cmd.arg(format!("/select,{}", p.display()));
                let _ = cmd.creation_flags(CREATE_NO_WINDOW).spawn();
                format!("open-path · {}", parent.display())
            } else {
                let _ = cmd.arg(path).creation_flags(CREATE_NO_WINDOW).spawn();
                format!("open · {path}")
            }
        } else {
            let _ = cmd.arg(path).creation_flags(CREATE_NO_WINDOW).spawn();
            format!("open · {path}")
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (p, open_containing);
        format!("open-hint · {path}")
    }
}

/// Unix ms → `YYYY-MM-DD HH:MM`（本地近似用 UTC 显示，避免 chrono 依赖）。
pub fn format_modified_ms(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    let secs = (ms / 1000) as i64;
    // 简易 UTC 分解（1970 起）；足够 stub / 列表展示。
    const DAY: i64 = 86_400;
    let days = secs.div_euclid(DAY);
    let tod = secs.rem_euclid(DAY);
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
    // Civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {hour:02}:{min:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_filter_and_query() {
        let c = SearchChrome {
            filter_idx: 5, // Folder
            ..Default::default()
        };
        assert_eq!(c.compose_query(""), "folder:");
        assert_eq!(c.compose_query("src"), "folder: src");
    }

    #[test]
    fn history_back_forward() {
        let mut c = SearchChrome::default();
        c.push_history("a");
        c.push_history("b");
        assert_eq!(c.history_back(), Some("a"));
        assert_eq!(c.history_forward(), Some("b"));
    }

    #[test]
    fn format_modified_nonzero() {
        let s = format_modified_ms(1_730_000_000_000);
        assert!(s.starts_with("20"));
        assert_eq!(format_modified_ms(0), "");
    }
}
