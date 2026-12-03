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
    Delete,
}

impl ResultAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::OpenPath => "Open Path",
            Self::CopyName => "Copy Name",
            Self::CopyFullPath => "Copy Full Path",
            Self::Properties => "Properties",
            Self::Delete => "Delete",
        }
    }

    pub fn all() -> &'static [ResultAction] {
        &[
            Self::Open,
            Self::OpenPath,
            Self::CopyName,
            Self::CopyFullPath,
            Self::Properties,
            Self::Delete,
        ]
    }
}

/// 结果内查找栏（Everything Edit → Find / Ctrl+F）。
#[derive(Debug, Clone, Default)]
pub struct FindBar {
    pub visible: bool,
    pub query: String,
    pub match_case: bool,
    pub highlight_all: bool,
    pub focused: bool,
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
    pub find_bar: FindBar,
    pub clipboard: String,
    pub last_action: String,
    /// 右键菜单窗口坐标（像素）。
    pub context_pos: Option<(f32, f32)>,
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
            find_bar: FindBar::default(),
            clipboard: String::new(),
            last_action: String::new(),
            context_pos: None,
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
        self.context_pos = None;
    }

    pub fn open_context_at(&mut self, row: usize, x: f32, y: f32) {
        self.context_row = Some(row);
        self.context_pos = Some((x, y));
    }

    pub fn open_find_bar(&mut self) {
        self.find_bar.visible = true;
        self.find_bar.focused = true;
    }

    pub fn close_find_bar(&mut self) {
        self.find_bar.visible = false;
        self.find_bar.focused = false;
        self.find_bar.query.clear();
    }
}

/// 在结果名中查找下一处（Everything Find bar）。
pub fn find_in_names(
    names: impl IntoIterator<Item = impl AsRef<str>>,
    query: &str,
    match_case: bool,
    from: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    let names: Vec<String> = names.into_iter().map(|s| s.as_ref().to_string()).collect();
    if names.is_empty() {
        return None;
    }
    let n = names.len();
    let start = from.unwrap_or(if forward { usize::MAX } else { 0 });
    let matches = |name: &str| -> bool {
        if match_case {
            name.contains(q)
        } else {
            name.to_ascii_lowercase().contains(&q.to_ascii_lowercase())
        }
    };
    if forward {
        let begin = start.wrapping_add(1).min(n);
        names
            .iter()
            .enumerate()
            .skip(begin)
            .chain(names.iter().enumerate().take(begin))
            .find(|(_, name)| matches(name))
            .map(|(i, _)| i)
    } else {
        let begin = start.min(n);
        names
            .iter()
            .enumerate()
            .take(begin)
            .rev()
            .chain(names.iter().enumerate().skip(begin).rev())
            .find(|(_, name)| matches(name))
            .map(|(i, _)| i)
    }
}

/// 简易 Type 列：按扩展名映射（完整 shell Type 后接）。
pub fn type_label(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "File folder";
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "exe" | "msi" | "com" => "Application",
        "dll" => "Application extension",
        "rs" => "Rust Source",
        "toml" => "TOML File",
        "json" => "JSON File",
        "md" => "Markdown File",
        "yml" | "yaml" => "YAML File",
        "csv" => "CSV File",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => "Image",
        "mp3" | "wav" | "flac" | "ogg" => "Audio",
        "mp4" | "mkv" | "avi" | "webm" => "Video",
        "zip" | "7z" | "rar" | "gz" | "tar" => "Compressed",
        "txt" | "log" => "Text Document",
        "html" | "htm" => "HTML Document",
        "pdf" => "PDF Document",
        "" => "File",
        _ => "File",
    }
}

/// 写入系统剪贴板（Windows：PowerShell Set-Clipboard；其它：仅返回提示）。
pub fn copy_text_to_clipboard(text: &str) -> String {
    if text.is_empty() {
        return "clipboard · empty".into();
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = format!("Set-Clipboard -Value '{}'", text.replace('\'', "''"));
        match Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
        {
            Ok(st) if st.success() => format!("copied · {text}"),
            Ok(st) => format!("clipboard failed · exit {st}"),
            Err(e) => format!("clipboard error · {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        format!("clipboard-hint · {text}")
    }
}

#[cfg(windows)]
fn ps_single_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// 打开结果 / 所在路径。
/// - `open_containing`：资源管理器选中该文件
/// - 否则：目录用 explorer，文件用 `cmd /C start` 按关联打开
pub fn activate_path(path: &str, open_containing: bool) -> String {
    let p = Path::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if open_containing {
            let mut cmd = Command::new("explorer");
            // explorer 要求 `/select,"C:\path with spaces\file"` 为单一参数。
            cmd.arg(format!("/select,\"{}\"", p.display()));
            let parent = p
                .parent()
                .map(|x| x.display().to_string())
                .unwrap_or_else(|| path.to_string());
            return match cmd.creation_flags(CREATE_NO_WINDOW).spawn() {
                Ok(_) => format!("open-path · {parent}"),
                Err(e) => format!("open-path error · {e}"),
            };
        }
        let is_dir = p.is_dir() || path.ends_with('\\') || path.ends_with('/');
        if is_dir {
            match Command::new("explorer")
                .arg(path)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                Ok(_) => format!("open-folder · {path}"),
                Err(e) => format!("open-folder error · {e}"),
            }
        } else {
            // `start` 需要：start "" "path with spaces"
            let quoted = format!("\"{path}\"");
            match Command::new("cmd")
                .args(["/C", "start", "", &quoted])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                Ok(_) => format!("open · {path}"),
                Err(e) => format!("open error · {e}"),
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (p, open_containing);
        format!("open-hint · {path}")
    }
}

/// 打开 Windows 外壳“属性”对话框（Shell.Application InvokeVerb）。
pub fn show_shell_properties(path: &str) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let p = Path::new(path);
        let parent = p
            .parent()
            .map(|x| x.display().to_string())
            .unwrap_or_default();
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_string();
        if parent.is_empty() {
            return format!("properties · missing parent · {path}");
        }
        let script = format!(
            "$s=New-Object -ComObject Shell.Application; $f=$s.NameSpace('{}'); if($null -ne $f){{ $i=$f.ParseName('{}'); if($null -ne $i){{ $i.InvokeVerb('Properties') }} }}",
            ps_single_quote(&parent),
            ps_single_quote(&name)
        );
        match Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            Ok(_) => format!("properties · {path}"),
            Err(e) => format!("properties error · {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        format!("properties-hint · {path}")
    }
}

/// 删除路径：`permanent=false` 进回收站，否则永久删除。
pub fn delete_path(path: &str, permanent: bool) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let p = Path::new(path);
        let lit = ps_single_quote(path);
        let script = if permanent {
            format!("Remove-Item -LiteralPath '{lit}' -Force -Recurse -ErrorAction Stop")
        } else if p.is_dir() {
            format!(
                "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory('{lit}','OnlyErrorDialogs','SendToRecycleBin')"
            )
        } else {
            format!(
                "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{lit}','OnlyErrorDialogs','SendToRecycleBin')"
            )
        };
        match Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
        {
            Ok(st) if st.success() => {
                if permanent {
                    format!("deleted · {path}")
                } else {
                    format!("recycle · {path}")
                }
            }
            Ok(st) => format!("delete failed · exit {} · {path}", st.code().unwrap_or(-1)),
            Err(e) => format!("delete error · {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = permanent;
        format!("delete-hint · {path}")
    }
}

/// Match Path 开启时，尽量把普通词改写成 gozd/Everything 可匹配路径的查询。
pub fn rewrite_query_for_match_path(query: &str, match_path: bool) -> String {
    let q = query.trim();
    if !match_path || q.is_empty() {
        return q.to_string();
    }
    // 已有修饰符 / 运算符则原样交给引擎。
    if q.contains(':') || q.contains('|') || q.contains('!') || q.contains('<') {
        return q.to_string();
    }
    format!("path:{q}")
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
        assert!(c.history.is_empty());
        c.push_history("a");
        c.push_history("b");
        assert_eq!(c.history_back(), Some("a"));
        assert_eq!(c.history_forward(), Some("b"));
    }

    #[test]
    fn rewrite_match_path_prefixes_simple_terms() {
        assert_eq!(rewrite_query_for_match_path("foo", true), "path:foo");
        assert_eq!(rewrite_query_for_match_path("ext:rs", true), "ext:rs");
        assert_eq!(rewrite_query_for_match_path("foo", false), "foo");
    }

    #[test]
    fn format_modified_nonzero() {
        let s = format_modified_ms(1_730_000_000_000);
        assert!(s.starts_with("20"));
        assert_eq!(format_modified_ms(0), "");
    }

    #[test]
    fn find_wraps_forward() {
        let names = ["alpha", "theme.json", "beta"];
        assert_eq!(find_in_names(names, "theme", false, Some(0), true), Some(1));
        assert_eq!(find_in_names(names, "a", false, Some(2), true), Some(0));
    }

    #[test]
    fn type_label_basics() {
        assert_eq!(type_label("x", true), "File folder");
        assert_eq!(type_label("a.rs", false), "Rust Source");
        assert_eq!(type_label("a.exe", false), "Application");
    }

    #[test]
    fn result_actions_include_delete_and_props() {
        assert!(ResultAction::all().contains(&ResultAction::Delete));
        assert!(ResultAction::all().contains(&ResultAction::Properties));
        assert!(show_shell_properties(r"C:\tmp\a.txt").contains("properties"));
        assert!(delete_path(r"C:\tmp\nope.txt", true).contains("delete"));
    }
}
