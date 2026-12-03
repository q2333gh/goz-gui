//! goz × Argus 宿主：快照、搜索、数据源（gozd / stub）。
//!
//! 分层：`Host` 持有状态；UI 线程只消费 [`UiSnapshot`]，按 [`TickOutcome`] 失效区域。

pub mod hotkey;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// UI 采样间隔（搜索防抖后的状态刷新）。
pub const UI_TICK: Duration = Duration::from_millis(50);

/// 数据源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DataSourceKind {
    /// 能连 gozd 则真源，否则 stub。
    #[default]
    Auto,
    Gozd,
    Stub,
}

impl DataSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gozd => "gozd",
            Self::Stub => "stub",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "gozd" | "goz" => Some(Self::Gozd),
            "stub" => Some(Self::Stub),
            _ => None,
        }
    }
}

/// 结果行（虚拟表）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResultRow {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified_ms: u64,
    pub is_dir: bool,
}

/// 排序列。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortColumn {
    #[default]
    Name,
    Path,
    Size,
    Modified,
    Extension,
    Type,
}

impl SortColumn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Path => "path",
            Self::Size => "size",
            Self::Modified => "modified",
            Self::Extension => "extension",
            Self::Type => "type",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Path => "Path",
            Self::Size => "Size",
            Self::Modified => "Date Modified",
            Self::Extension => "Extension",
            Self::Type => "Type",
        }
    }
}

fn extension_of(name: &str, is_dir: bool) -> String {
    if is_dir {
        return String::new();
    }
    std::path::Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn type_label_of(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "File folder";
    }
    match extension_of(name, false).as_str() {
        "rs" => "Rust Source",
        "exe" | "msi" | "com" => "Application",
        "dll" => "Dynamic Link Library",
        "txt" | "md" | "log" => "Text Document",
        "json" | "toml" | "yaml" | "yml" | "xml" => "Config",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => "Image",
        "mp3" | "wav" | "flac" | "m4a" => "Audio",
        "mp4" | "mkv" | "avi" | "webm" => "Video",
        "zip" | "7z" | "rar" | "tar" | "gz" => "Compressed",
        "pdf" | "doc" | "docx" => "Document",
        _ => "File",
    }
}

/// UI 只读快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSnapshot {
    pub query: String,
    pub results: Vec<ResultRow>,
    pub match_count: u64,
    pub sort: SortColumn,
    pub sort_desc: bool,
    pub configured_source: DataSourceKind,
    pub active_source: DataSourceKind,
    pub source_detail: String,
    pub gozd_ready: bool,
    pub theme: String,
    pub indexing: bool,
    pub last_error: Option<String>,
    pub search_ms: u64,
    pub match_case: bool,
    pub match_path: bool,
}

impl Default for UiSnapshot {
    fn default() -> Self {
        Self {
            query: String::new(),
            results: Vec::new(),
            match_count: 0,
            sort: SortColumn::Name,
            sort_desc: false,
            configured_source: DataSourceKind::Auto,
            active_source: DataSourceKind::Stub,
            source_detail: "stub".into(),
            gozd_ready: false,
            theme: "light".into(),
            indexing: false,
            last_error: None,
            search_ms: 0,
            match_case: false,
            match_path: false,
        }
    }
}

/// tick 失效提示（对齐 Argus / CVAU RegionLedger）。
#[derive(Debug, Clone, Default)]
pub struct TickOutcome {
    pub query_changed: bool,
    pub results_changed: bool,
    pub status_changed: bool,
}

/// 宿主配置。
#[derive(Debug, Clone)]
pub struct HostConfig {
    pub data_source: DataSourceKind,
    pub theme: String,
    pub locale: String,
    pub layer_source: String,
    pub layer_theme: String,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            data_source: DataSourceKind::Auto,
            theme: "light".into(),
            locale: "auto".into(),
            layer_source: "default".into(),
            layer_theme: "default".into(),
        }
    }
}

impl HostConfig {
    /// CLI → env(`GAU_*`) → settings.json → 默认。
    pub fn resolve(argv: Option<&[String]>) -> Self {
        let mut cfg = Self::default();
        if let Some(file) = load_settings() {
            if let Some(s) = file.data_source.as_deref().and_then(DataSourceKind::parse) {
                cfg.data_source = s;
                cfg.layer_source = "settings".into();
            }
            if let Some(t) = file.theme {
                cfg.theme = t;
                cfg.layer_theme = "settings".into();
            }
            if let Some(l) = file.locale {
                cfg.locale = l;
            }
        }
        if let Ok(v) = std::env::var("GAU_DATA_SOURCE") {
            if let Some(s) = DataSourceKind::parse(&v) {
                cfg.data_source = s;
                cfg.layer_source = "env".into();
            }
        }
        if let Ok(v) = std::env::var("GAU_THEME") {
            cfg.theme = v;
            cfg.layer_theme = "env".into();
        }
        if let Ok(v) = std::env::var("GAU_LOCALE") {
            cfg.locale = v;
        }
        if let Some(args) = argv {
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--stub" => {
                        cfg.data_source = DataSourceKind::Stub;
                        cfg.layer_source = "cli".into();
                    }
                    "--data-source" => {
                        if let Some(v) = args.get(i + 1) {
                            if let Some(s) = DataSourceKind::parse(v) {
                                cfg.data_source = s;
                                cfg.layer_source = "cli".into();
                            }
                            i += 1;
                        }
                    }
                    "--theme" => {
                        if let Some(v) = args.get(i + 1) {
                            cfg.theme = v.clone();
                            cfg.layer_theme = "cli".into();
                            i += 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SettingsFile {
    data_source: Option<String>,
    theme: Option<String>,
    locale: Option<String>,
    hotkey_enabled: Option<bool>,
}

/// 配置目录：`%LOCALAPPDATA%\goz-gui-argus`（Linux：`~/.config/goz-gui-argus`）。
/// 同目录放置 `settings.json`、`Bookmarks.csv`、`Filters.csv`。
pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("GAU_SETTINGS") {
        let path = PathBuf::from(p);
        if let Some(parent) = path.parent() {
            return parent.to_path_buf();
        }
        return path;
    }
    #[cfg(windows)]
    {
        if let Ok(base) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(base).join("goz-gui-argus");
        }
    }
    dirs_fallback()
}

/// `%LOCALAPPDATA%\goz-gui-argus\settings.json`（Linux：`~/.config/goz-gui-argus`）。
pub fn settings_path() -> PathBuf {
    if let Ok(p) = std::env::var("GAU_SETTINGS") {
        return PathBuf::from(p);
    }
    config_dir().join("settings.json")
}

fn dirs_fallback() -> PathBuf {
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".config").join("goz-gui-argus");
    }
    PathBuf::from(".goz-gui-argus")
}

fn load_settings() -> Option<SettingsFile> {
    let path = settings_path();
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_settings(file: &SettingsFile) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(file).unwrap_or_else(|_| "{}".into());
    std::fs::write(path, text)
}

pub fn save_settings_theme(theme: &str) -> std::io::Result<()> {
    let mut file = load_settings().unwrap_or_default();
    file.theme = Some(theme.to_string());
    write_settings(&file)
}

pub fn save_settings_locale(locale: &str) -> std::io::Result<()> {
    let mut file = load_settings().unwrap_or_default();
    file.locale = Some(locale.to_string());
    write_settings(&file)
}

pub fn save_settings_data_source(source: &str) -> std::io::Result<()> {
    let mut file = load_settings().unwrap_or_default();
    file.data_source = Some(source.to_string());
    write_settings(&file)
}

struct HostInner {
    cfg: HostConfig,
    snap: UiSnapshot,
    pending_query: String,
    last_search_at: Instant,
    dirty_query: bool,
    match_case: bool,
    match_path: bool,
}

/// 宿主。
#[derive(Clone)]
pub struct Host {
    inner: Arc<Mutex<HostInner>>,
}

impl Host {
    pub fn with_config(cfg: HostConfig) -> Self {
        let active = resolve_active(cfg.data_source);
        // 空查询也给 stub 示范行，便于首屏有表。
        let (rows, ms) = stub_search("", false, false);
        let match_count = rows.len() as u64;
        let snap = UiSnapshot {
            configured_source: cfg.data_source,
            theme: cfg.theme.clone(),
            active_source: active.0,
            source_detail: active.1,
            gozd_ready: active.0 == DataSourceKind::Gozd,
            results: rows,
            match_count,
            search_ms: ms,
            ..Default::default()
        };
        Self {
            inner: Arc::new(Mutex::new(HostInner {
                cfg,
                snap,
                pending_query: String::new(),
                last_search_at: Instant::now(),
                dirty_query: false,
                match_case: false,
                match_path: false,
            })),
        }
    }

    pub fn config(&self) -> HostConfig {
        self.inner.lock().expect("host").cfg.clone()
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.inner.lock().expect("host").snap.clone()
    }

    pub fn set_query(&self, q: &str) {
        let mut g = self.inner.lock().expect("host");
        if g.pending_query == q {
            return;
        }
        g.pending_query = q.to_string();
        g.dirty_query = true;
        g.last_search_at = Instant::now();
        g.snap.query = q.to_string();
    }

    pub fn set_match_options(&self, match_case: bool, match_path: bool) {
        let mut g = self.inner.lock().expect("host");
        if g.match_case == match_case && g.match_path == match_path {
            return;
        }
        g.match_case = match_case;
        g.match_path = match_path;
        g.snap.match_case = match_case;
        g.snap.match_path = match_path;
        g.dirty_query = true;
        g.last_search_at = Instant::now();
    }

    pub fn set_sort(&self, col: SortColumn) {
        let mut g = self.inner.lock().expect("host");
        if g.snap.sort == col {
            g.snap.sort_desc = !g.snap.sort_desc;
        } else {
            g.snap.sort = col;
            g.snap.sort_desc = matches!(col, SortColumn::Size | SortColumn::Modified);
        }
        let sort = g.snap.sort;
        let desc = g.snap.sort_desc;
        sort_rows(&mut g.snap.results, sort, desc);
    }

    pub fn set_theme(&self, theme: &str) {
        let mut g = self.inner.lock().expect("host");
        g.cfg.theme = theme.to_string();
        g.snap.theme = theme.to_string();
        let _ = save_settings_theme(theme);
    }

    pub fn set_locale(&self, locale: &str) {
        let mut g = self.inner.lock().expect("host");
        g.cfg.locale = locale.to_string();
        let _ = save_settings_locale(locale);
    }

    pub fn set_data_source(&self, source: DataSourceKind) {
        let mut g = self.inner.lock().expect("host");
        g.cfg.data_source = source;
        g.cfg.layer_source = "settings".into();
        let active = resolve_active(source);
        g.snap.configured_source = source;
        g.snap.active_source = active.0;
        g.snap.source_detail = active.1;
        g.snap.gozd_ready = active.0 == DataSourceKind::Gozd;
        let _ = save_settings_data_source(source.as_str());
    }

    /// 推进：防抖搜索 + 状态探活。
    pub fn tick(&self) -> TickOutcome {
        let mut out = TickOutcome::default();
        let mut g = self.inner.lock().expect("host");
        if g.dirty_query && g.last_search_at.elapsed() >= Duration::from_millis(80) {
            let q = g.pending_query.clone();
            let source = g.snap.active_source;
            let match_case = g.match_case;
            let match_path = g.match_path;
            let started = Instant::now();
            let rows = match source {
                DataSourceKind::Gozd => {
                    search_gozd(&q, match_case, match_path).unwrap_or_else(|e| {
                        g.snap.last_error = Some(e);
                        g.snap.active_source = DataSourceKind::Stub;
                        g.snap.source_detail = "fallback-stub · gozd unavailable".into();
                        g.snap.gozd_ready = false;
                        out.status_changed = true;
                        stub_search(&q, match_case, match_path).0
                    })
                }
                _ => stub_search(&q, match_case, match_path).0,
            };
            g.snap.search_ms = started.elapsed().as_millis() as u64;
            g.snap.results = rows;
            g.snap.match_count = g.snap.results.len() as u64;
            let sort = g.snap.sort;
            let desc = g.snap.sort_desc;
            sort_rows(&mut g.snap.results, sort, desc);
            g.snap.query = q;
            g.dirty_query = false;
            out.query_changed = true;
            out.results_changed = true;
        }
        // 偶发探活（auto）
        if matches!(
            g.cfg.data_source,
            DataSourceKind::Auto | DataSourceKind::Gozd
        ) && g.snap.active_source == DataSourceKind::Stub
        {
            if let Some((kind, detail)) = try_probe_gozd() {
                g.snap.active_source = kind;
                g.snap.source_detail = detail;
                g.snap.gozd_ready = kind == DataSourceKind::Gozd;
                g.snap.last_error = None;
                out.status_changed = true;
            }
        }
        out
    }
}

fn resolve_active(configured: DataSourceKind) -> (DataSourceKind, String) {
    match configured {
        DataSourceKind::Stub => (DataSourceKind::Stub, "stub".into()),
        DataSourceKind::Gozd => {
            if let Some(v) = try_probe_gozd() {
                v
            } else {
                (
                    DataSourceKind::Stub,
                    "fallback-stub · gozd not reachable".into(),
                )
            }
        }
        DataSourceKind::Auto => {
            if let Some(v) = try_probe_gozd() {
                v
            } else {
                (DataSourceKind::Stub, "fallback-stub · auto".into())
            }
        }
    }
}

fn try_probe_gozd() -> Option<(DataSourceKind, String)> {
    pipe::probe().map(|d| (DataSourceKind::Gozd, d))
}

fn search_gozd(query: &str, match_case: bool, match_path: bool) -> Result<Vec<ResultRow>, String> {
    // gozd QueryRequest 暂无独立 match_path 字段：用 path: 改写近似 Everything Match Path。
    let q = if match_path {
        let t = query.trim();
        if t.is_empty() || t.contains(':') || t.contains('|') || t.contains('!') || t.contains('<')
        {
            t.to_string()
        } else {
            format!("path:{t}")
        }
    } else {
        query.to_string()
    };
    pipe::search_with_options(&q, match_case)
}

fn peel_prefix<'a>(q: &'a str, prefix: &str) -> Option<&'a str> {
    let lower = q.to_ascii_lowercase();
    if lower.starts_with(prefix) {
        Some(&q[prefix.len()..])
    } else {
        None
    }
}

fn peel_search_modifiers(raw: &str) -> (bool, bool, bool, bool, String) {
    let mut path = false;
    let mut whole = false;
    let mut regex = false;
    let mut content = false;
    let mut q = raw.trim().to_string();
    loop {
        if let Some(rest) = peel_prefix(&q, "path:") {
            path = true;
            q = rest.to_string();
            continue;
        }
        if let Some(rest) = peel_prefix(&q, "content:") {
            content = true;
            q = rest.to_string();
            continue;
        }
        if let Some(rest) = peel_prefix(&q, "regex:") {
            regex = true;
            q = rest.to_string();
            continue;
        }
        if let Some(rest) = peel_prefix(&q, "ww:")
            .or_else(|| peel_prefix(&q, "wholeword:"))
            .or_else(|| peel_prefix(&q, "whole-word:"))
        {
            whole = true;
            q = rest.to_string();
            continue;
        }
        break;
    }
    let _ = (regex, content); // stub：regex/content 近似为子串/文件名匹配
    (path, whole, regex, content, q)
}

fn stub_whole_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let h = hay.as_bytes();
    let n = needle.as_bytes();
    let mut i = 0;
    while i + n.len() <= h.len() {
        if &h[i..i + n.len()] == n {
            let left_ok = i == 0 || !is_word(hay[..i].chars().next_back().unwrap_or(' '));
            let right = i + n.len();
            let right_ok =
                right >= hay.len() || !is_word(hay[right..].chars().next().unwrap_or(' '));
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn stub_search(query: &str, match_case: bool, match_path: bool) -> (Vec<ResultRow>, u64) {
    let started = Instant::now();
    let corpus: &[(&str, &str, u64, u64, bool)] = &[
        (
            "goz-gui.exe",
            r"C:\Program Files\goz-gui\goz-gui.exe",
            5_242_880,
            1_730_000_000_000,
            false,
        ),
        (
            "gozd.exe",
            r"C:\Program Files\goz\gozd.exe",
            3_145_728,
            1_730_000_100_000,
            false,
        ),
        (
            "README.md",
            r"C:\code\goz-gui\README.md",
            12_288,
            1_730_000_200_000,
            false,
        ),
        (
            "theme.json",
            r"C:\code\goz-gui\resources\theme.json",
            4_574,
            1_730_000_300_000,
            false,
        ),
        (
            "Cargo.toml",
            r"C:\code\goz-gui\Cargo.toml",
            1_024,
            1_730_000_400_000,
            false,
        ),
        ("Argus", r"C:\code\Argus", 0, 1_730_000_500_000, true),
        (
            "search_history.csv",
            r"C:\Users\btwl\AppData\Roaming\goz-gui\Search History.csv",
            8_192,
            1_730_000_600_000,
            false,
        ),
        (
            "filters.csv",
            r"C:\Users\btwl\AppData\Roaming\goz-gui\Filters.csv",
            2_048,
            1_730_000_700_000,
            false,
        ),
        (
            "bookmarks.csv",
            r"C:\Users\btwl\AppData\Roaming\goz-gui\Bookmarks.csv",
            3_072,
            1_730_000_800_000,
            false,
        ),
        (
            "gau-ui",
            r"C:\code\goz-gui\crates\gau-ui",
            0,
            1_730_000_900_000,
            true,
        ),
        (
            "regions.rs",
            r"C:\code\goz-gui\crates\gau-ui\src\regions.rs",
            6_211,
            1_730_001_000_000,
            false,
        ),
        (
            "tables.rs",
            r"C:\code\goz-gui\crates\gau-ui\src\tables.rs",
            12_030,
            1_730_001_100_000,
            false,
        ),
        (
            "view.rs",
            r"C:\code\goz-gui\crates\gau-ui\src\view.rs",
            45_000,
            1_730_001_200_000,
            false,
        ),
        (
            "pipe.rs",
            r"C:\code\goz-gui\crates\gau-host\src\pipe.rs",
            13_000,
            1_730_001_300_000,
            false,
        ),
        (
            "demo.mp3",
            r"C:\Music\demo.mp3",
            4_200_000,
            1_730_001_400_000,
            false,
        ),
        (
            "shot.png",
            r"C:\Pictures\shot.png",
            880_000,
            1_730_001_500_000,
            false,
        ),
        (
            "clip.mp4",
            r"C:\Videos\clip.mp4",
            50_000_000,
            1_730_001_600_000,
            false,
        ),
        (
            "archive.zip",
            r"C:\Downloads\archive.zip",
            2_200_000,
            1_730_001_700_000,
            false,
        ),
        (
            "resources",
            r"C:\code\goz-gui\resources",
            0,
            1_730_001_800_000,
            true,
        ),
        (
            "windows-screenshot.yml",
            r"C:\code\goz-gui\.github\workflows\windows-screenshot.yml",
            4_600,
            1_730_001_900_000,
            false,
        ),
    ];
    let (mod_path, mod_whole, _mod_regex, _mod_content, peeled) =
        peel_search_modifiers(query.trim());
    let use_path = match_path || mod_path;
    let raw = peeled.trim();
    let mut folder_only = false;
    let mut exts: Vec<String> = Vec::new();
    let mut terms: Vec<String> = Vec::new();
    for tok in raw.split_whitespace() {
        if tok.eq_ignore_ascii_case("folder:") {
            folder_only = true;
        } else if let Some(rest) = tok
            .strip_prefix("ext:")
            .or_else(|| tok.strip_prefix("EXT:"))
        {
            for e in rest.split(';') {
                if !e.is_empty() {
                    exts.push(e.to_ascii_lowercase());
                }
            }
        } else {
            terms.push(tok.to_string());
        }
    }
    let mut rows: Vec<ResultRow> = corpus
        .iter()
        .filter(|(name, path, _, _, is_dir)| {
            if folder_only && !*is_dir {
                return false;
            }
            if !exts.is_empty() {
                let lower = name.to_ascii_lowercase();
                let ok = exts.iter().any(|e| lower.ends_with(&format!(".{e}")));
                if !ok {
                    return false;
                }
            }
            if terms.is_empty() {
                return true;
            }
            terms.iter().all(|t| {
                let (hay_name, hay_path, needle) = if match_case {
                    ((*name).to_string(), (*path).to_string(), t.clone())
                } else {
                    (
                        name.to_ascii_lowercase(),
                        path.to_ascii_lowercase(),
                        t.to_ascii_lowercase(),
                    )
                };
                if mod_whole {
                    if use_path {
                        stub_whole_word(&hay_path, &needle) || stub_whole_word(&hay_name, &needle)
                    } else {
                        stub_whole_word(&hay_name, &needle)
                    }
                } else if use_path {
                    hay_path.contains(&needle) || hay_name.contains(&needle)
                } else {
                    hay_name.contains(&needle)
                }
            })
        })
        .map(|(name, path, size, modified_ms, is_dir)| ResultRow {
            name: (*name).into(),
            path: (*path).into(),
            size: *size,
            modified_ms: *modified_ms,
            is_dir: *is_dir,
        })
        .collect();
    // 空查询时复制几页，模拟虚拟表压力。
    if raw.is_empty() && rows.len() < 80 {
        let base = rows.clone();
        for i in 1..5 {
            for r in &base {
                rows.push(ResultRow {
                    name: format!("{}~{i}", r.name),
                    path: format!("{}\\copy{i}", r.path),
                    size: r.size.saturating_add(i * 17),
                    modified_ms: r.modified_ms.saturating_add(i * 1000),
                    is_dir: r.is_dir,
                });
            }
        }
    }
    let ms = started.elapsed().as_millis() as u64;
    (rows, ms)
}

fn sort_rows(rows: &mut [ResultRow], sort: SortColumn, desc: bool) {
    rows.sort_by(|a, b| {
        let ord = match sort {
            SortColumn::Name => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase()),
            SortColumn::Path => a
                .path
                .to_ascii_lowercase()
                .cmp(&b.path.to_ascii_lowercase()),
            SortColumn::Size => a.size.cmp(&b.size),
            SortColumn::Modified => a.modified_ms.cmp(&b.modified_ms),
            SortColumn::Extension => {
                extension_of(&a.name, a.is_dir).cmp(&extension_of(&b.name, b.is_dir))
            }
            SortColumn::Type => {
                type_label_of(&a.name, a.is_dir).cmp(type_label_of(&b.name, b.is_dir))
            }
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

/// Unix ms → `YYYY-MM-DD HH:MM`（UTC 分解，避免额外时间库）。
pub fn format_modified_ms(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    let secs = (ms / 1000) as i64;
    const DAY: i64 = 86_400;
    let days = secs.div_euclid(DAY);
    let tod = secs.rem_euclid(DAY);
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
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

/// 人类可读尺寸。
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn open_path_hint(path: &Path) -> String {
    path.display().to_string()
}

pub mod pipe;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_filters_by_query() {
        let (rows, _) = stub_search("theme", false, false);
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| {
            r.name.to_ascii_lowercase().contains("theme")
                || r.path.to_ascii_lowercase().contains("theme")
        }));
    }

    #[test]
    fn host_tick_applies_debounced_search() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        host.set_query("regions");
        std::thread::sleep(Duration::from_millis(100));
        let out = host.tick();
        assert!(out.results_changed || out.query_changed);
        let snap = host.snapshot();
        assert_eq!(snap.query, "regions");
        assert!(snap.match_count >= 1);
    }

    #[test]
    fn sort_toggles_desc_on_same_column() {
        let host = Host::with_config(HostConfig::default());
        host.set_sort(SortColumn::Size);
        let a = host.snapshot();
        host.set_sort(SortColumn::Size);
        let b = host.snapshot();
        assert_eq!(a.sort, SortColumn::Size);
        assert_ne!(a.sort_desc, b.sort_desc);
    }

    #[test]
    fn format_size_units() {
        assert_eq!(format_size(500), "500 B");
        assert!(format_size(2048).contains("KB"));
        assert!(format_size(3_000_000).contains("MB"));
    }
}
