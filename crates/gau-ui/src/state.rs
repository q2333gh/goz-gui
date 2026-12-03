//! 无 GPUI 的桌面状态机（headless / 单测）；窗口渲染见 `view`（Windows）。

use std::time::Duration;

use gau_host::{config_dir, settings_path, Host, SortColumn, UiSnapshot};

use crate::a11y::A11yAnnouncer;
use crate::caption::CaptionLayout;
use crate::chrome::{
    activate_path, copy_text_to_clipboard, delete_path, find_in_names, rename_path,
    show_shell_properties, LeftDock, ResultAction, ResultsView, SearchChrome, BUILTIN_FILTERS,
};
use crate::dialogs::{DialogHost, DialogOutcome, DialogRequest};
use crate::flyout::FlyoutHost;
use crate::i18n::{t, Locale, LocalePref};
use crate::input_buf::SearchInput;
use crate::nav::Page;
use crate::pages::{BookmarksList, FiltersList, FoldersList, PreviewState, SettingsModel};
use crate::presence::PresenceController;
use crate::regions::{RegionCache, RegionKind};
use crate::tables::VirtualTableState;
use crate::theme::ThemeMode;
use crate::tips::TipController;
use crate::tray::TrayState;
use crate::window_chrome::WindowChrome;
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct AppState {
    pub page: Page,
    pub theme: ThemeMode,
    pub locale_pref: LocalePref,
    pub snapshot: UiSnapshot,
    pub host: Host,
    pub regions: RegionCache,
    pub results_table: VirtualTableState,
    pub draft_query: String,
    pub search: SearchInput,
    pub tips: TipController,
    pub caption: CaptionLayout,
    pub chrome: WindowChrome,
    pub tray: TrayState,
    pub folders: FoldersList,
    pub filters: FiltersList,
    pub bookmarks: BookmarksList,
    pub preview: PreviewState,
    pub settings: SettingsModel,
    pub dialogs: DialogHost,
    pub flyout: FlyoutHost,
    pub presence: PresenceController,
    pub a11y: A11yAnnouncer,
    pub selected: Option<usize>,
    pub status: String,
    pub search_chrome: SearchChrome,
    /// 兼容 Windows view：解析后的界面是否中文。
    pub zh: bool,
    /// 双击打开：上次单击的行与时间。
    pub last_row_click: Option<(usize, std::time::Instant)>,
    /// 标题栏 / File→Exit 请求的窗口操作（由 view ticker 执行）。
    pub pending_window_op: Option<WindowOp>,
    /// 确认对话框通过后执行的动作。
    pub pending_confirm: Option<PendingConfirm>,
    /// File → New Window（由 view 菜单回调打开第二窗）。
    pub pending_new_window: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOp {
    Close,
    Minimize,
    Zoom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirm {
    DeletePath { path: String, permanent: bool },
    DeletePaths { paths: Vec<String>, permanent: bool },
    RenamePath { path: String },
    EditFilter { idx: usize },
    EditBookmark { idx: usize },
    RemoveFolder { path: String },
    RemoveFilter { idx: usize },
    RemoveBookmark { idx: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SessionState {
    query: String,
    match_case: bool,
    match_path: bool,
    match_whole_word: bool,
    match_regex: bool,
    match_content: bool,
    results_view: String,
    show_filter_bar: bool,
    show_preview: bool,
    show_status_bar: bool,
}

impl AppState {
    pub fn new(host: Host) -> Self {
        let snapshot = host.snapshot();
        let cfg = host.config();
        let theme = ThemeMode::parse(&cfg.theme).unwrap_or(ThemeMode::Light);
        let locale_pref = LocalePref::parse(&cfg.locale).unwrap_or_default();
        let zh = locale_pref.resolve() == Locale::ZhCn;
        let dir = config_dir();
        let settings =
            SettingsModel::from_host_config(&cfg.theme, &cfg.locale, cfg.data_source, true);
        let mut search = SearchInput::new();
        search.set_text(snapshot.query.clone());
        let mut results_table = VirtualTableState::default();
        results_table.on_sort_or_query_or_theme(
            theme.as_str(),
            "bytes",
            &snapshot.query,
            snapshot.sort.as_str(),
        );
        let mut search_chrome = SearchChrome {
            history: SearchChrome::load_history(&dir),
            ..Default::default()
        };
        if let Ok(text) = std::fs::read_to_string(SearchChrome::session_path(&dir)) {
            if let Ok(session) = serde_json::from_str::<SessionState>(&text) {
                search_chrome.match_case = session.match_case;
                search_chrome.match_path = session.match_path;
                search_chrome.match_whole_word = session.match_whole_word;
                search_chrome.match_regex = session.match_regex;
                search_chrome.match_content = session.match_content;
                search_chrome.show_filter_bar = session.show_filter_bar;
                search_chrome.show_preview = session.show_preview;
                search_chrome.show_status_bar = session.show_status_bar;
                search_chrome.results_view = match session.results_view.as_str() {
                    "thumbnails" | "Thumbnails" => ResultsView::Thumbnails,
                    "list" | "List" => ResultsView::List,
                    _ => ResultsView::Details,
                };
                if !session.query.is_empty() {
                    search.set_text(session.query);
                }
            }
        }
        let mut out = Self {
            page: Page::Search,
            theme,
            locale_pref,
            draft_query: search.text.clone(),
            search,
            tips: TipController::new(),
            caption: CaptionLayout::default(),
            chrome: WindowChrome::default(),
            tray: TrayState::new(),
            folders: FoldersList::load(&dir),
            filters: FiltersList::load(&dir),
            bookmarks: BookmarksList::load(&dir),
            preview: PreviewState::default(),
            settings,
            dialogs: DialogHost::default(),
            flyout: FlyoutHost::default(),
            presence: PresenceController::default(),
            a11y: A11yAnnouncer::default(),
            snapshot,
            host,
            regions: RegionCache::new(),
            results_table,
            selected: None,
            status: "ready".into(),
            search_chrome,
            zh,
            last_row_click: None,
            pending_window_op: None,
            pending_confirm: None,
            pending_new_window: false,
        };
        if !out.search.text.is_empty() {
            let q = out.search.text.clone();
            out.draft_query = q;
            out.resync_search();
            out.apply_host_tick();
        }
        out
    }

    pub fn persist_session(&self) {
        let dir = config_dir();
        let _ = self.search_chrome.save_history(&dir);
        let session = SessionState {
            query: self.search.text.clone(),
            match_case: self.search_chrome.match_case,
            match_path: self.search_chrome.match_path,
            match_whole_word: self.search_chrome.match_whole_word,
            match_regex: self.search_chrome.match_regex,
            match_content: self.search_chrome.match_content,
            results_view: match self.search_chrome.results_view {
                ResultsView::Details => "details".into(),
                ResultsView::List => "list".into(),
                ResultsView::Thumbnails => "thumbnails".into(),
            },
            show_filter_bar: self.search_chrome.show_filter_bar,
            show_preview: self.search_chrome.show_preview,
            show_status_bar: self.search_chrome.show_status_bar,
        };
        if let Ok(text) = serde_json::to_string_pretty(&session) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(SearchChrome::session_path(&dir), text);
        }
    }

    pub fn locale(&self) -> Locale {
        self.locale_pref.resolve()
    }

    pub fn tr(&self, key: &str) -> &'static str {
        t(self.locale(), key)
    }

    pub fn navigate(&mut self, page: Page) {
        // Everything 式：Folders/Filters/Bookmarks 为左侧停靠，结果表始终可见。
        match page {
            Page::Search => {
                self.search_chrome.left_dock = LeftDock::None;
                self.page = Page::Search;
            }
            Page::Folders => {
                self.search_chrome.left_dock = if self.search_chrome.left_dock == LeftDock::Folders
                {
                    LeftDock::None
                } else {
                    LeftDock::Folders
                };
                self.page = Page::Search;
            }
            Page::Filters => {
                self.search_chrome.left_dock = if self.search_chrome.left_dock == LeftDock::Filters
                {
                    LeftDock::None
                } else {
                    LeftDock::Filters
                };
                self.page = Page::Search;
            }
            Page::Bookmarks => {
                self.search_chrome.left_dock =
                    if self.search_chrome.left_dock == LeftDock::Bookmarks {
                        LeftDock::None
                    } else {
                        LeftDock::Bookmarks
                    };
                self.page = Page::Search;
            }
            Page::Settings => {
                self.page = Page::Settings;
            }
        }
        self.presence.navigate(self.page);
        self.a11y.announce_page(self.page, self.zh);
        self.regions.apply_navigate();
        self.status = format!(
            "page · {} · dock={:?}",
            self.page.id(),
            self.search_chrome.left_dock
        );
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.cycle();
        self.settings.theme = self.theme;
        self.host.set_theme(self.theme.as_str());
        self.snapshot = self.host.snapshot();
        self.results_table.on_sort_or_query_or_theme(
            self.theme.as_str(),
            "bytes",
            &self.snapshot.query,
            self.snapshot.sort.as_str(),
        );
        self.regions.invalidate(RegionKind::Page, "theme");
        self.status = format!("theme · {}", self.theme.as_str());
    }

    pub fn set_locale_pref(&mut self, pref: LocalePref) {
        self.locale_pref = pref;
        self.settings.locale = pref;
        self.zh = pref.resolve() == Locale::ZhCn;
        self.host.set_locale(pref.as_str());
        self.regions.invalidate(RegionKind::Navigation, "locale");
        self.regions.invalidate(RegionKind::Toolbar, "locale");
        self.regions.invalidate(RegionKind::Page, "locale");
        self.status = format!("locale · {}", pref.as_str());
    }

    pub fn apply_settings(&mut self) {
        let model = self.settings.clone();
        self.theme = model.theme;
        self.locale_pref = model.locale;
        self.zh = model.locale.resolve() == Locale::ZhCn;
        self.host.set_theme(model.theme.as_str());
        self.host.set_locale(model.locale.as_str());
        self.host.set_data_source(model.data_source);
        let _ = model.save_json(&settings_path());
        self.snapshot = self.host.snapshot();
        self.results_table.on_sort_or_query_or_theme(
            self.theme.as_str(),
            "bytes",
            &self.snapshot.query,
            self.snapshot.sort.as_str(),
        );
        self.regions.invalidate(RegionKind::Page, "settings");
        self.regions.invalidate(RegionKind::Toolbar, "settings");
        self.regions.invalidate(RegionKind::Navigation, "settings");
        self.status = format!(
            "settings · theme={} locale={} source={} hotkey={}",
            model.theme.as_str(),
            model.locale.as_str(),
            model.data_source.as_str(),
            model.hotkey_enabled
        );
    }

    pub fn apply_host_tick(&mut self) {
        let outcome = self.host.tick();
        if outcome.query_changed || outcome.results_changed || outcome.status_changed {
            self.snapshot = self.host.snapshot();
            self.regions.apply_tick(&outcome);
            if outcome.results_changed || outcome.query_changed {
                self.results_table.on_sort_or_query_or_theme(
                    self.theme.as_str(),
                    "bytes",
                    &self.snapshot.query,
                    self.snapshot.sort.as_str(),
                );
            }
            if outcome.results_changed {
                self.a11y
                    .announce_matches(self.snapshot.match_count, self.zh);
                let n = self.snapshot.results.len();
                match self.selected {
                    Some(i) if i < n => {}
                    _ if n > 0 => self.select_result(Some(0)),
                    _ => self.select_result(None),
                }
            }
            // Region replay：消费 dirty 并标记已重放。
            for kind in [
                RegionKind::Toolbar,
                RegionKind::TableBody,
                RegionKind::Status,
            ] {
                if self.regions.should_replay(kind) {
                    self.regions.mark_replayed(kind);
                }
            }
            self.status = format!(
                "{} · {} matches · {} ms · {}",
                self.snapshot.active_source.as_str(),
                self.snapshot.match_count,
                self.snapshot.search_ms,
                self.snapshot.source_detail
            );
        }
        // tip 时序推进
        if self.tips.should_rebuild_text() {
            if let Some(i) = self.tips.hover_row() {
                if let Some(r) = self.snapshot.results.get(i) {
                    self.tips.set_text(format!("{} — {}", r.name, r.path));
                }
            }
        }
        let _ = self.tips.tick_visibility();
    }

    pub fn submit_query(&mut self, q: &str) {
        self.draft_query = q.to_string();
        self.search.set_text(q);
        self.search_chrome.push_history(q);
        let _ = self.search_chrome.save_history(&config_dir());
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "edit");
        self.apply_host_tick();
        self.persist_session();
    }

    fn effective_query(&self) -> String {
        self.search_chrome.compose_query(&self.search.text)
    }

    pub fn resync_search(&mut self) {
        self.host
            .set_match_options(self.search_chrome.match_case, self.search_chrome.match_path);
        self.host.set_query(&self.effective_query());
    }

    /// 键入搜索（真输入路径；对齐 Input 缓冲）。
    pub fn type_search_char(&mut self, ch: char) {
        self.search.focused = true;
        self.search_chrome.find_bar.focused = false;
        self.search.insert_char(ch);
        self.draft_query = self.search.text.clone();
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "type");
    }

    pub fn search_backspace(&mut self) {
        self.search.focused = true;
        self.search_chrome.find_bar.focused = false;
        self.search.backspace();
        self.draft_query = self.search.text.clone();
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "backspace");
    }

    /// 结果列表相对移动（Everything：方向键不抢搜索焦点）。
    pub fn move_selection(&mut self, delta: isize) {
        let n = self.snapshot.results.len();
        if n == 0 {
            self.select_result(None);
            return;
        }
        let cur = self
            .selected
            .or(self.results_table.selection.primary)
            .unwrap_or(0);
        let next = if delta >= 0 {
            (cur + delta as usize).min(n - 1)
        } else {
            cur.saturating_sub((-delta) as usize)
        };
        self.select_result(Some(next));
        self.ensure_row_visible(next);
    }

    pub fn ensure_row_visible(&mut self, idx: usize) {
        let row_h = self.results_table.row_height.max(1.0);
        let view_h = self.results_table.viewport_height.max(row_h);
        let y = idx as f32 * row_h;
        if y < self.results_table.scroll_y {
            self.results_table.scroll_y = y;
        } else if y + row_h > self.results_table.scroll_y + view_h {
            self.results_table.scroll_y = (y + row_h - view_h).max(0.0);
        }
        self.regions.invalidate(RegionKind::TableBody, "scroll-sel");
    }

    /// 单击 / 双击：短间隔同名行 → 打开。
    pub fn click_result_row(&mut self, idx: usize) -> bool {
        self.click_result_row_mods(idx, false, false)
    }

    /// Shift = 范围；Ctrl = 切换多选；否则单击/双击打开。
    pub fn click_result_row_mods(&mut self, idx: usize, shift: bool, ctrl: bool) -> bool {
        self.search_chrome.context_row = None;
        self.search_chrome.context_pos = None;
        if shift {
            let from = self
                .selected
                .or(self.results_table.selection.primary)
                .unwrap_or(idx);
            self.results_table.selection.select_range(from, idx);
            self.selected = Some(idx);
            self.status = format!(
                "selected {} rows",
                self.results_table.selection.indices().len()
            );
            self.regions.invalidate(RegionKind::TableBody, "shift-sel");
            return false;
        }
        if ctrl {
            self.results_table.selection.toggle(idx);
            self.selected = Some(idx);
            self.status = format!(
                "selected {} rows",
                self.results_table.selection.indices().len()
            );
            self.regions.invalidate(RegionKind::TableBody, "ctrl-sel");
            return false;
        }
        let now = std::time::Instant::now();
        let dbl = matches!(
            self.last_row_click,
            Some((prev, t)) if prev == idx && now.duration_since(t).as_millis() < 450
        );
        self.last_row_click = Some((idx, now));
        self.select_result(Some(idx));
        if dbl {
            self.activate_selected(false);
        }
        dbl
    }

    pub fn copy_selection(&mut self, full_path: bool) {
        let idxs = self.results_table.selection.indices();
        let idxs = if idxs.is_empty() {
            self.selected
                .or(self.search_chrome.context_row)
                .into_iter()
                .collect::<Vec<_>>()
        } else {
            idxs
        };
        if idxs.is_empty() {
            self.status = "copy · no selection".into();
            return;
        }
        let mut parts = Vec::new();
        for i in idxs {
            if let Some(row) = self.snapshot.results.get(i) {
                parts.push(if full_path {
                    row.path.clone()
                } else {
                    row.name.clone()
                });
            }
        }
        let text = parts.join("\n");
        self.search_chrome.clipboard = text.clone();
        self.status = copy_text_to_clipboard(&text);
        self.search_chrome.last_action = self.status.clone();
    }

    pub fn clear_search(&mut self) {
        self.search.set_text("");
        self.draft_query.clear();
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "clear");
        self.apply_host_tick();
    }

    pub fn toggle_match_case(&mut self) {
        self.search_chrome.match_case = !self.search_chrome.match_case;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "case");
        self.regions.invalidate(RegionKind::Status, "case");
        self.apply_host_tick();
        self.persist_session();
    }

    pub fn toggle_match_path(&mut self) {
        self.search_chrome.match_path = !self.search_chrome.match_path;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "path");
        self.regions.invalidate(RegionKind::Status, "path");
        self.apply_host_tick();
        self.persist_session();
    }

    pub fn toggle_match_whole_word(&mut self) {
        self.search_chrome.match_whole_word = !self.search_chrome.match_whole_word;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "ww");
        self.regions.invalidate(RegionKind::Status, "ww");
        self.apply_host_tick();
        self.persist_session();
    }

    pub fn toggle_match_regex(&mut self) {
        self.search_chrome.match_regex = !self.search_chrome.match_regex;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "regex");
        self.regions.invalidate(RegionKind::Status, "regex");
        self.apply_host_tick();
        self.persist_session();
    }

    pub fn toggle_match_content(&mut self) {
        self.search_chrome.match_content = !self.search_chrome.match_content;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "content");
        self.regions.invalidate(RegionKind::Status, "content");
        self.apply_host_tick();
        self.status = if self.search_chrome.match_content {
            "content · prefixed content: (gozd/client may scan files)".into()
        } else {
            "content · off".into()
        };
        self.persist_session();
    }

    pub fn set_filter_idx(&mut self, idx: usize) {
        if idx >= BUILTIN_FILTERS.len() {
            return;
        }
        self.search_chrome.filter_idx = idx;
        self.resync_search();
        self.regions.invalidate(RegionKind::Toolbar, "filter");
        self.regions.invalidate(RegionKind::Status, "filter");
        self.apply_host_tick();
    }

    pub fn history_back(&mut self) {
        if let Some(q) = self.search_chrome.history_back().map(str::to_string) {
            self.search.set_text(&q);
            self.draft_query = q;
            self.resync_search();
            self.apply_host_tick();
        }
    }

    pub fn history_forward(&mut self) {
        if let Some(q) = self.search_chrome.history_forward().map(str::to_string) {
            self.search.set_text(&q);
            self.draft_query = q;
            self.resync_search();
            self.apply_host_tick();
        }
    }

    pub fn activate_selected(&mut self, open_path: bool) {
        let idx = self
            .selected
            .or(self.search_chrome.context_row)
            .or(self.results_table.selection.primary);
        let Some(i) = idx else {
            self.status = "no selection".into();
            return;
        };
        let Some(row) = self.snapshot.results.get(i) else {
            return;
        };
        let msg = activate_path(&row.path, open_path);
        self.search_chrome.last_action = msg.clone();
        self.status = msg;
        self.search_chrome.context_row = None;
    }

    pub fn run_result_action(&mut self, action: ResultAction) {
        let idx = self.search_chrome.context_row.or(self.selected);
        let Some(i) = idx else {
            self.status = "no selection".into();
            return;
        };
        let Some(row) = self.snapshot.results.get(i).cloned() else {
            return;
        };
        match action {
            ResultAction::Open => {
                self.status = activate_path(&row.path, false);
            }
            ResultAction::OpenPath => {
                self.status = activate_path(&row.path, true);
            }
            ResultAction::CopyName => {
                self.search_chrome.clipboard = row.name.clone();
                self.status = copy_text_to_clipboard(&row.name);
            }
            ResultAction::CopyFullPath => {
                self.search_chrome.clipboard = row.path.clone();
                self.status = copy_text_to_clipboard(&row.path);
            }
            ResultAction::Properties => {
                self.status = show_shell_properties(&row.path);
            }
            ResultAction::Rename => {
                self.request_rename_path(row.path, row.name);
                return;
            }
            ResultAction::Delete => {
                self.request_delete_path(row.path, false);
                return;
            }
        }
        self.search_chrome.last_action = self.status.clone();
        self.search_chrome.context_row = None;
        self.search_chrome.context_pos = None;
    }

    pub fn request_delete_path(&mut self, path: String, permanent: bool) {
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path.as_str())
            .to_string();
        self.pending_confirm = Some(PendingConfirm::DeletePath { path, permanent });
        self.dialogs
            .show(DialogRequest::confirm_delete(self.zh, &name));
        self.search_chrome.context_row = None;
        self.search_chrome.context_pos = None;
    }

    pub fn request_rename_path(&mut self, path: String, current_name: String) {
        self.pending_confirm = Some(PendingConfirm::RenamePath { path });
        self.dialogs
            .show(DialogRequest::prompt_rename(self.zh, &current_name));
        self.search_chrome.context_row = None;
        self.search_chrome.context_pos = None;
    }

    fn remove_result_paths(&mut self, paths: &[String]) {
        let set: std::collections::BTreeSet<&str> = paths.iter().map(String::as_str).collect();
        self.snapshot
            .results
            .retain(|r| !set.contains(r.path.as_str()));
        self.snapshot.match_count = self.snapshot.results.len() as u64;
        if let Some(i) = self.selected {
            if i >= self.snapshot.results.len() {
                self.selected = self.snapshot.results.len().checked_sub(1);
            }
        }
        self.results_table.selection.clear();
        if let Some(i) = self.selected {
            self.results_table.selection.select_single(i);
        }
        self.regions.invalidate(RegionKind::TableBody, "delete");
        self.regions.invalidate(RegionKind::Status, "delete");
    }

    pub fn toggle_folder_include(&mut self, idx: usize) {
        if let Some(on) = self.folders.toggle_include(idx) {
            let _ = self.persist_lists();
            self.status = format!(
                "folder · {} · {}",
                if on { "include" } else { "exclude" },
                self.folders
                    .entries
                    .get(idx)
                    .map(|e| e.path.as_str())
                    .unwrap_or("")
            );
            self.regions.invalidate(RegionKind::Page, "folders");
        }
    }

    pub fn request_edit_filter(&mut self, idx: usize) {
        let Some(search) = self.filters.entries.get(idx).map(|e| e.search.clone()) else {
            return;
        };
        self.pending_confirm = Some(PendingConfirm::EditFilter { idx });
        let mut req = DialogRequest::prompt_rename(self.zh, &search);
        req.title = if self.zh {
            "编辑筛选".into()
        } else {
            "Edit Filter".into()
        };
        req.body = if self.zh {
            "筛选搜索表达式：".into()
        } else {
            "Filter search expression:".into()
        };
        self.dialogs.show(req);
    }

    pub fn request_edit_bookmark(&mut self, idx: usize) {
        let Some(search) = self.bookmarks.entries.get(idx).map(|e| e.search.clone()) else {
            return;
        };
        self.pending_confirm = Some(PendingConfirm::EditBookmark { idx });
        let mut req = DialogRequest::prompt_rename(self.zh, &search);
        req.title = if self.zh {
            "编辑书签".into()
        } else {
            "Edit Bookmark".into()
        };
        req.body = if self.zh {
            "书签搜索表达式：".into()
        } else {
            "Bookmark search expression:".into()
        };
        self.dialogs.show(req);
    }

    pub fn request_rename_selection(&mut self) {
        let idx = self
            .selected
            .or(self.search_chrome.context_row)
            .or(self.results_table.selection.primary);
        let Some(i) = idx else {
            self.status = "rename · no selection".into();
            return;
        };
        let Some(row) = self.snapshot.results.get(i).cloned() else {
            return;
        };
        self.request_rename_path(row.path, row.name);
    }

    pub fn request_delete_selection(&mut self, permanent: bool) {
        let mut idxs = self.results_table.selection.indices();
        if idxs.is_empty() {
            if let Some(i) = self
                .selected
                .or(self.search_chrome.context_row)
                .or(self.results_table.selection.primary)
            {
                idxs.push(i);
            }
        }
        if idxs.is_empty() {
            self.status = "delete · no selection".into();
            return;
        }
        let paths: Vec<String> = idxs
            .iter()
            .filter_map(|i| self.snapshot.results.get(*i).map(|r| r.path.clone()))
            .collect();
        if paths.len() == 1 {
            self.request_delete_path(paths[0].clone(), permanent);
            return;
        }
        let n = paths.len();
        self.pending_confirm = Some(PendingConfirm::DeletePaths { paths, permanent });
        self.dialogs.show(DialogRequest::confirm_delete(
            self.zh,
            &format!("{n} items"),
        ));
        self.search_chrome.context_row = None;
        self.search_chrome.context_pos = None;
    }

    pub fn finish_dialog(&mut self, outcome: DialogOutcome) {
        let closed = self.dialogs.close(outcome);
        let prompt = closed.and_then(|d| d.input);
        match outcome {
            DialogOutcome::Confirmed => {
                if let Some(action) = self.pending_confirm.take() {
                    self.run_pending_confirm(action, prompt);
                }
            }
            DialogOutcome::Cancelled | DialogOutcome::Dismissed => {
                if self.pending_confirm.take().is_some() {
                    self.status = "cancelled".into();
                }
            }
        }
    }

    fn run_pending_confirm(&mut self, action: PendingConfirm, prompt: Option<String>) {
        match action {
            PendingConfirm::DeletePath { path, permanent } => {
                self.status = delete_path(&path, permanent);
                self.search_chrome.last_action = self.status.clone();
                self.remove_result_paths(&[path]);
            }
            PendingConfirm::DeletePaths { paths, permanent } => {
                let mut ok = 0usize;
                let mut last = String::new();
                for path in &paths {
                    last = delete_path(path, permanent);
                    if last.starts_with("recycle") || last.starts_with("deleted") {
                        ok += 1;
                    }
                }
                self.status = format!("delete · {ok}/{} · {last}", paths.len());
                self.search_chrome.last_action = self.status.clone();
                self.remove_result_paths(&paths);
            }
            PendingConfirm::RenamePath { path } => {
                let new_name = prompt.unwrap_or_default();
                self.status = rename_path(&path, &new_name);
                self.search_chrome.last_action = self.status.clone();
                if self.status.starts_with("renamed") {
                    if let Some(row) = self.snapshot.results.iter_mut().find(|r| r.path == path) {
                        let parent = std::path::Path::new(&path)
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        row.name = new_name.clone();
                        row.path = if parent.is_empty() {
                            new_name
                        } else {
                            format!(
                                "{parent}{}{new_name}",
                                if parent.ends_with('\\') || parent.ends_with('/') {
                                    ""
                                } else if parent.contains('\\') {
                                    "\\"
                                } else {
                                    "/"
                                }
                            )
                        };
                    }
                }
                self.regions.invalidate(RegionKind::TableBody, "rename");
                self.regions.invalidate(RegionKind::Status, "rename");
            }
            PendingConfirm::EditFilter { idx } => {
                let search = prompt.unwrap_or_default();
                if self.filters.update_search(idx, search.trim()) {
                    let _ = self.persist_lists();
                    self.status = format!("filter updated · #{idx}");
                } else {
                    self.status = "filter edit · missing".into();
                }
                self.regions.invalidate(RegionKind::Page, "filters");
            }
            PendingConfirm::EditBookmark { idx } => {
                let search = prompt.unwrap_or_default();
                if self.bookmarks.update_search(idx, search.trim()) {
                    let _ = self.persist_lists();
                    self.status = format!("bookmark updated · #{idx}");
                } else {
                    self.status = "bookmark edit · missing".into();
                }
                self.regions.invalidate(RegionKind::Page, "bookmarks");
            }
            PendingConfirm::RemoveFolder { path } => {
                self.folders.remove(&path);
                let _ = self.persist_lists();
                self.status = format!("folder removed · {path}");
                self.regions.invalidate(RegionKind::Page, "folders");
            }
            PendingConfirm::RemoveFilter { idx } => {
                let name = self
                    .filters
                    .entries
                    .get(idx)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                self.filters.remove_at(idx);
                let _ = self.persist_lists();
                self.status = format!("filter removed · {name}");
                self.regions.invalidate(RegionKind::Page, "filters");
            }
            PendingConfirm::RemoveBookmark { idx } => {
                let name = self
                    .bookmarks
                    .entries
                    .get(idx)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                self.bookmarks.remove_at(idx);
                let _ = self.persist_lists();
                self.status = format!("bookmark removed · {name}");
                self.regions.invalidate(RegionKind::Page, "bookmarks");
            }
        }
    }

    pub fn add_folder_from_context(&mut self) {
        let path = self
            .selected
            .and_then(|i| self.snapshot.results.get(i))
            .map(|r| {
                if r.is_dir {
                    r.path.clone()
                } else {
                    std::path::Path::new(&r.path)
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| r.path.clone())
                }
            })
            .or_else(|| {
                let q = self.search.text.trim();
                if q.is_empty() {
                    None
                } else {
                    Some(q.to_string())
                }
            });
        let Some(path) = path else {
            self.status = "folder add · pick a result or type a path".into();
            return;
        };
        self.folders.add(path.clone());
        let _ = self.persist_lists();
        self.status = format!("folder added · {path}");
        self.regions.invalidate(RegionKind::Page, "folders");
    }

    pub fn add_filter_from_search(&mut self) {
        let q = self.search.text.trim();
        if q.is_empty() {
            self.status = "filter add · search box empty".into();
            return;
        }
        let name = if q.chars().count() > 24 {
            format!("{}…", q.chars().take(24).collect::<String>())
        } else {
            q.to_string()
        };
        self.filters.add(name.clone(), q);
        let _ = self.persist_lists();
        self.status = format!("filter added · {name}");
        self.regions.invalidate(RegionKind::Page, "filters");
    }

    pub fn add_bookmark_from_context(&mut self) {
        if let Some(i) = self.selected {
            if let Some(r) = self.snapshot.results.get(i) {
                self.bookmarks.add(r.name.clone(), r.path.clone());
                let _ = self.persist_lists();
                self.status = format!("bookmark · {}", r.name);
                self.regions.invalidate(RegionKind::Page, "bookmarks");
                return;
            }
        }
        let q = self.search.text.clone();
        if q.trim().is_empty() {
            self.status = "bookmark · nothing selected".into();
            return;
        }
        self.bookmarks.add(q.clone(), q.clone());
        let _ = self.persist_lists();
        self.status = format!("bookmark search · {q}");
        self.regions.invalidate(RegionKind::Page, "bookmarks");
    }

    pub fn request_remove_folder(&mut self, path: String) {
        let name = path.clone();
        self.pending_confirm = Some(PendingConfirm::RemoveFolder { path });
        self.dialogs
            .show(DialogRequest::confirm_delete(self.zh, &name));
    }

    pub fn request_remove_filter(&mut self, idx: usize) {
        let name = self
            .filters
            .entries
            .get(idx)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| format!("#{idx}"));
        self.pending_confirm = Some(PendingConfirm::RemoveFilter { idx });
        self.dialogs
            .show(DialogRequest::confirm_delete(self.zh, &name));
    }

    pub fn request_remove_bookmark(&mut self, idx: usize) {
        let name = self
            .bookmarks
            .entries
            .get(idx)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| format!("#{idx}"));
        self.pending_confirm = Some(PendingConfirm::RemoveBookmark { idx });
        self.dialogs
            .show(DialogRequest::confirm_delete(self.zh, &name));
    }

    pub fn set_results_view(&mut self, view: ResultsView) {
        self.search_chrome.results_view = view;
        self.status = format!("view · {view:?}");
        self.regions.invalidate(RegionKind::TableBody, "view");
        self.regions.invalidate(RegionKind::Status, "view");
        self.persist_session();
    }

    pub fn select_all_results(&mut self) {
        let n = self.snapshot.results.len();
        if n == 0 {
            return;
        }
        self.results_table.selection.select_range(0, n - 1);
        self.selected = Some(0);
        self.status = format!("selected {n}");
        self.regions.invalidate(RegionKind::TableBody, "select-all");
    }

    pub fn toggle_results_view(&mut self) {
        let next = match self.search_chrome.results_view {
            ResultsView::Details => ResultsView::List,
            ResultsView::List => ResultsView::Thumbnails,
            ResultsView::Thumbnails => ResultsView::Details,
        };
        self.set_results_view(next);
    }

    pub fn open_find_bar(&mut self) {
        self.search_chrome.open_find_bar();
        self.search.focused = false;
        self.status = "find bar".into();
        self.regions.invalidate(RegionKind::Page, "find");
    }

    pub fn close_find_bar(&mut self) {
        self.search_chrome.close_find_bar();
        self.regions.invalidate(RegionKind::Page, "find");
    }

    pub fn find_next(&mut self, forward: bool) {
        let q = self.search_chrome.find_bar.query.clone();
        let case = self.search_chrome.find_bar.match_case;
        let from = self.selected.or(self.results_table.selection.primary);
        let names: Vec<&str> = self
            .snapshot
            .results
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        match find_in_names(names, &q, case, from, forward) {
            Some(i) => {
                self.select_result(Some(i));
                let total = self.snapshot.results.len().max(1);
                let row_h = self.results_table.row_height;
                let view_h = self.results_table.viewport_height.max(row_h);
                let y = (i as f32 * row_h - view_h * 0.3).max(0.0);
                self.results_table.scroll_y = y;
                self.status = format!(
                    "find · {} of {} · {}",
                    i + 1,
                    total,
                    if forward { "next" } else { "prev" }
                );
            }
            None => {
                self.status = if q.is_empty() {
                    "find · empty".into()
                } else {
                    format!("find · not found · {q}")
                };
            }
        }
        self.regions.invalidate(RegionKind::TableBody, "find");
        self.regions.invalidate(RegionKind::Status, "find");
    }

    pub fn invert_selection(&mut self) {
        let n = self.snapshot.results.len();
        if n == 0 {
            return;
        }
        let selected: std::collections::BTreeSet<usize> =
            self.results_table.selection.indices().into_iter().collect();
        let inverted: Vec<usize> = (0..n).filter(|i| !selected.contains(i)).collect();
        if inverted.is_empty() {
            self.results_table.selection.clear();
            self.selected = None;
            self.status = "selection cleared".into();
        } else {
            let primary = inverted.first().copied();
            self.results_table
                .selection
                .set_multi(inverted.iter().copied(), primary);
            self.selected = primary;
            self.status = format!("inverted · {} selected", inverted.len());
        }
        self.regions.invalidate(RegionKind::TableBody, "invert");
    }

    pub fn run_menu_command(&mut self, menu: &str, item: &str) {
        match (menu, item) {
            ("File", "Exit") => {
                self.persist_session();
                self.tray.apply(crate::tray::TrayAction::Quit);
                self.pending_window_op = Some(WindowOp::Close);
                self.status = "exit".into();
            }
            ("File", "New Window") => {
                self.pending_new_window = true;
                self.status = "new window".into();
            }
            ("File", "Open") => self.activate_selected(false),
            ("File", "Open Path") => self.activate_selected(true),
            ("File", "Rename") => self.request_rename_selection(),
            ("File", "Delete") => self.request_delete_selection(false),
            ("File", "Export...") => {
                let n = self.snapshot.results.len();
                let dir = config_dir();
                let path = dir.join("export-results.csv");
                let mut csv = String::from("Name,Path,Size,Modified,IsDir\n");
                for r in &self.snapshot.results {
                    csv.push_str(&format!(
                        "\"{}\",\"{}\",{},{},{}\n",
                        r.name.replace('"', "\"\""),
                        r.path.replace('"', "\"\""),
                        r.size,
                        r.modified_ms,
                        r.is_dir
                    ));
                }
                match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, csv)) {
                    Ok(()) => self.status = format!("exported {n} → {}", path.display()),
                    Err(e) => self.status = format!("export failed · {e}"),
                }
            }
            ("Edit", "Find...") | ("Edit", "Find") => self.open_find_bar(),
            ("Edit", "Select All") => self.select_all_results(),
            ("Edit", "Invert Selection") => self.invert_selection(),
            ("Edit", "Copy") => self.copy_selection(true),
            ("Edit", "Copy Full Path Name") | ("Edit", "Copy Path") => self.copy_selection(true),
            ("Edit", "Copy Name") => self.copy_selection(false),
            ("Edit", "Paste") => {
                self.status = if self.search_chrome.clipboard.is_empty() {
                    "paste into search · clipboard empty".into()
                } else {
                    let clip = self.search_chrome.clipboard.clone();
                    for ch in clip.chars() {
                        if !ch.is_control() {
                            self.type_search_char(ch);
                        }
                    }
                    self.apply_host_tick();
                    format!("paste into search · {clip}")
                };
            }
            ("View", "Refresh") | ("View", "Refresh...") => {
                self.resync_search();
                self.apply_host_tick();
                self.status = "refresh".into();
            }
            ("View", "Preview") => {
                self.search_chrome.show_preview = !self.search_chrome.show_preview;
                self.status = format!("preview · {}", self.search_chrome.show_preview);
                self.regions.invalidate(RegionKind::Page, "preview");
            }
            ("View", "Filter Bar") => {
                self.search_chrome.show_filter_bar = !self.search_chrome.show_filter_bar;
                self.status = format!("filter bar · {}", self.search_chrome.show_filter_bar);
                self.regions.invalidate(RegionKind::Toolbar, "filter-bar");
            }
            ("View", "Status Bar") => {
                self.search_chrome.show_status_bar = !self.search_chrome.show_status_bar;
                self.status = format!("status bar · {}", self.search_chrome.show_status_bar);
                self.regions.invalidate(RegionKind::Status, "status-bar");
            }
            ("View", "Details") => self.set_results_view(ResultsView::Details),
            ("View", "List") => self.set_results_view(ResultsView::List),
            ("View", "Thumbnails") | ("View", "Medium Thumbnails") => {
                self.set_results_view(ResultsView::Thumbnails)
            }
            ("Search", "Match Case") => self.toggle_match_case(),
            ("Search", "Match Path") => self.toggle_match_path(),
            ("Search", "Match Whole Word") | ("Search", "Whole Word") => {
                self.toggle_match_whole_word()
            }
            ("Search", "Regex") | ("Search", "Match Regex") => self.toggle_match_regex(),
            ("Search", "Match Content") | ("Search", "Content") => self.toggle_match_content(),
            ("Search", "Advanced Search...") => {
                self.search.focused = true;
                self.dialogs.show(DialogRequest::info(
                    if self.zh {
                        "高级搜索"
                    } else {
                        "Advanced Search"
                    },
                    if self.zh {
                        "在搜索框输入 Everything 语法：\n· 空格 = AND\n· | = OR\n· ! = NOT\n· ext:rs  size:>1mb\n· path:C:\\code  folder:\n· 工具栏 Path / Aa 切换匹配模式"
                    } else {
                        "Type Everything syntax in the search box:\n· space = AND\n· | = OR\n· ! = NOT\n· ext:rs  size:>1mb\n· path:C:\\code  folder:\n· Toolbar Path / Aa toggle match modes"
                    },
                    self.zh,
                ));
            }
            ("History", "Back") => self.history_back(),
            ("History", "Forward") => self.history_forward(),
            ("History", "Restore Previous Session") => {
                let dir = config_dir();
                if let Ok(text) = std::fs::read_to_string(SearchChrome::session_path(&dir)) {
                    if let Ok(session) = serde_json::from_str::<SessionState>(&text) {
                        self.search_chrome.match_case = session.match_case;
                        self.search_chrome.match_path = session.match_path;
                        self.search_chrome.match_whole_word = session.match_whole_word;
                        self.search_chrome.match_regex = session.match_regex;
                        self.search_chrome.match_content = session.match_content;
                        self.search_chrome.show_filter_bar = session.show_filter_bar;
                        self.search_chrome.show_preview = session.show_preview;
                        self.search_chrome.show_status_bar = session.show_status_bar;
                        self.search_chrome.results_view = match session.results_view.as_str() {
                            "thumbnails" | "Thumbnails" => ResultsView::Thumbnails,
                            "list" | "List" => ResultsView::List,
                            _ => ResultsView::Details,
                        };
                        if !session.query.is_empty() {
                            self.submit_query(&session.query);
                        } else {
                            self.resync_search();
                            self.apply_host_tick();
                        }
                        self.status = "session restored".into();
                        self.regions.invalidate(RegionKind::Page, "session");
                        return;
                    }
                }
                if let Some(q) = self.search_chrome.history.first().cloned() {
                    self.submit_query(&q);
                } else {
                    self.status = "history empty".into();
                }
            }
            ("Bookmarks", "Add to Bookmarks...") => self.add_bookmark_from_context(),
            ("Bookmarks", "Organize Bookmarks...") => {
                self.navigate(Page::Bookmarks);
            }
            ("Tools", "Options...") => self.navigate(Page::Settings),
            ("Tools", "Run History") => {
                self.flyout.open_menu("history");
            }
            ("Index", "Index Status") => {
                let local = format!(
                    "UI · source={} · {}\nmatches={} · query={} · sort={}{}",
                    self.snapshot.active_source.as_str(),
                    self.snapshot.source_detail,
                    self.snapshot.match_count,
                    self.snapshot.query,
                    self.snapshot.sort.as_str(),
                    if self.snapshot.sort_desc {
                        " ↓"
                    } else {
                        " ↑"
                    }
                );
                let body = match gau_host::pipe::fetch_status() {
                    Ok(s) => format!(
                        "{local}\n\ngozd:\n{}",
                        gau_host::pipe::format_daemon_status(&s)
                    ),
                    Err(e) => format!("{local}\n\ngozd status unavailable · {e}"),
                };
                self.dialogs.show(DialogRequest::info(
                    if self.zh {
                        "索引状态"
                    } else {
                        "Index Status"
                    },
                    body,
                    self.zh,
                ));
            }
            ("Index", "Force Rebuild") => {
                self.resync_search();
                self.apply_host_tick();
                self.dialogs.show(DialogRequest::info(
                    if self.zh {
                        "重建索引"
                    } else {
                        "Force Rebuild"
                    },
                    if self.zh {
                        "gozd 尚未暴露重建索引 API。\n已刷新当前查询；请在 gozd 服务侧触发重建后再搜。"
                    } else {
                        "gozd does not expose a rebuild API yet.\nCurrent query was refreshed; trigger rebuild on the gozd side, then search again."
                    },
                    self.zh,
                ));
            }
            ("Help", "Search Syntax") => {
                self.dialogs.show(DialogRequest::info(
                    if self.zh {
                        "搜索语法"
                    } else {
                        "Search Syntax"
                    },
                    if self.zh {
                        "space = AND\n| = OR\n! = NOT\next:rs;toml\nfolder:\npath:C:\\code\nsize:>1mb\ndatemodified:today\nAa = 区分大小写 · Path = 匹配完整路径"
                    } else {
                        "space = AND\n| = OR\n! = NOT\next:rs;toml\nfolder:\npath:C:\\code\nsize:>1mb\ndatemodified:today\nAa = match case · Path = match full path"
                    },
                    self.zh,
                ));
            }
            ("Help", "About goz-gui...") | ("Help", "About") => {
                self.dialogs.show(DialogRequest::about(self.zh));
            }
            _ => {
                self.status = format!("menu · {menu} · {item}");
            }
        }
        self.search_chrome.menu_open = None;
        self.regions.invalidate(RegionKind::Page, "menu");
    }

    pub fn hover_result_row(&mut self, row: Option<usize>) {
        self.tips.on_hover_row(row);
        if self.tips.should_rebuild_text() {
            if let Some(i) = row {
                if let Some(r) = self.snapshot.results.get(i) {
                    self.tips.set_text(format!("{} — {}", r.name, r.path));
                }
            }
        }
        let _ = self.tips.tick_visibility();
    }

    pub fn select_result(&mut self, index: Option<usize>) {
        self.selected = index;
        self.results_table.selection.clear();
        if let Some(i) = index {
            self.results_table.selection.select_single(i);
            if let Some(r) = self.snapshot.results.get(i) {
                self.preview
                    .select_optional_row(Some(r.path.as_str()), r.is_dir);
                self.a11y
                    .announce_selection(&r.name, &r.path, i, self.snapshot.results.len());
            }
        } else {
            self.preview.select_optional(None);
        }
        self.regions.invalidate(RegionKind::TableBody, "select");
        self.regions.invalidate(RegionKind::Page, "preview");
    }

    pub fn set_sort(&mut self, col: SortColumn) {
        self.host.set_sort(col);
        self.snapshot = self.host.snapshot();
        self.results_table.on_sort_or_query_or_theme(
            self.theme.as_str(),
            "bytes",
            &self.snapshot.query,
            self.snapshot.sort.as_str(),
        );
        self.regions.invalidate(RegionKind::TableBody, "sort");
    }

    pub fn persist_lists(&self) -> std::io::Result<()> {
        let dir = config_dir();
        self.folders.save(&dir)?;
        self.filters.save(&dir)?;
        self.bookmarks.save(&dir)?;
        Ok(())
    }

    pub fn reload_lists(&mut self) {
        let dir = config_dir();
        self.folders = FoldersList::load(&dir);
        self.filters = FiltersList::load(&dir);
        self.bookmarks = BookmarksList::load(&dir);
        self.regions.invalidate(RegionKind::Page, "lists");
    }
}

/// 无窗冒烟：推进 tick + 导航（任意 OS）。
pub fn run_headless_smoke(host: &Host, ticks: u32) -> String {
    let mut desktop = AppState::new(host.clone());
    desktop.submit_query("theme");
    for _ in 0..ticks {
        std::thread::sleep(Duration::from_millis(30));
        desktop.apply_host_tick();
    }
    for &page in Page::SIDEBAR {
        desktop.navigate(page);
    }
    desktop.navigate(Page::Search);
    desktop.set_sort(SortColumn::Size);
    desktop.cycle_theme();
    if !desktop.snapshot.results.is_empty() {
        desktop.select_result(Some(0));
    }
    desktop.settings.cycle_locale();
    desktop.apply_settings();
    format!(
        "page={} matches={} theme={} locale={} toolbar={} table={} nav={} folders={} filters={} bookmarks={}",
        desktop.page.id(),
        desktop.snapshot.match_count,
        desktop.theme.as_str(),
        desktop.locale_pref.as_str(),
        desktop.regions.count(RegionKind::Toolbar),
        desktop.regions.count(RegionKind::TableBody),
        desktop.regions.count(RegionKind::Navigation),
        desktop.folders.entries.len(),
        desktop.filters.entries.len(),
        desktop.bookmarks.entries.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gau_host::{DataSourceKind, HostConfig};

    #[test]
    fn headless_smoke_navigates_and_searches() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            theme: "light".into(),
            ..HostConfig::default()
        });
        let report = run_headless_smoke(&host, 3);
        assert!(report.contains("page=Search"), "{report}");
        assert!(report.contains("matches="), "{report}");
    }

    #[test]
    fn arrow_move_and_enter_semantics() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            theme: "light".into(),
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        st.submit_query("theme");
        st.apply_host_tick();
        std::thread::sleep(Duration::from_millis(100));
        st.apply_host_tick();
        assert!(!st.snapshot.results.is_empty());
        st.select_result(Some(0));
        st.move_selection(1);
        assert_eq!(st.selected, Some(1.min(st.snapshot.results.len() - 1)));
        st.move_selection(-10);
        assert_eq!(st.selected, Some(0));
        let opened = st.click_result_row(0);
        assert!(!opened);
        let opened = st.click_result_row(0);
        assert!(opened);
    }

    #[test]
    fn menu_copy_and_bookmark_wire() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        st.submit_query("theme");
        std::thread::sleep(Duration::from_millis(100));
        st.apply_host_tick();
        st.select_result(Some(0));
        st.run_menu_command("Edit", "Copy");
        assert!(!st.search_chrome.clipboard.is_empty());
        st.run_menu_command("Edit", "Find...");
        assert!(st.search_chrome.find_bar.visible);
        st.run_menu_command("File", "Open Path");
        assert!(st.status.contains("open"));
        st.run_menu_command("View", "Thumbnails");
        assert_eq!(st.search_chrome.results_view, ResultsView::Thumbnails);
        st.run_menu_command("View", "Filter Bar");
        assert!(!st.search_chrome.show_filter_bar);
        st.add_bookmark_from_context();
        assert!(!st.bookmarks.entries.is_empty());
    }

    #[test]
    fn delete_confirm_then_cancel() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        st.select_result(Some(0));
        let path = st.snapshot.results[0].path.clone();
        st.request_delete_path(path, false);
        assert!(st.dialogs.is_open());
        assert!(st.pending_confirm.is_some());
        st.finish_dialog(DialogOutcome::Cancelled);
        assert!(!st.dialogs.is_open());
        assert!(st.pending_confirm.is_none());
        assert_eq!(st.status, "cancelled");
    }

    #[test]
    fn invert_selection_flips_rows() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        let n = st.snapshot.results.len();
        assert!(n >= 2);
        st.select_result(Some(0));
        st.invert_selection();
        assert!(!st.results_table.selection.contains(0));
        assert_eq!(st.results_table.selection.indices().len(), n - 1);
        st.run_menu_command("Help", "Search Syntax");
        assert!(st.dialogs.is_open());
    }

    #[test]
    fn search_modes_and_rename_prompt() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        // Session restore may leave modes on; pin baselines before toggle.
        st.search_chrome.match_whole_word = false;
        st.search_chrome.match_regex = false;
        st.toggle_match_whole_word();
        assert!(st.search_chrome.match_whole_word);
        st.toggle_match_regex();
        assert!(st.search_chrome.match_regex);
        st.set_results_view(ResultsView::List);
        assert_eq!(st.search_chrome.results_view, ResultsView::List);
        st.select_result(Some(0));
        let name = st.snapshot.results[0].name.clone();
        let path = st.snapshot.results[0].path.clone();
        st.request_rename_path(path, name);
        assert!(st.dialogs.is_prompt());
        st.finish_dialog(DialogOutcome::Cancelled);
        assert_eq!(st.status, "cancelled");
    }

    #[test]
    fn multi_select_new_window_and_folder_toggle() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        assert!(st.snapshot.results.len() >= 3);
        st.click_result_row_mods(0, false, false);
        st.click_result_row_mods(2, true, false);
        assert!(st.results_table.selection.contains(0));
        assert!(st.results_table.selection.contains(1));
        assert!(st.results_table.selection.contains(2));
        st.click_result_row_mods(1, false, true);
        assert!(!st.results_table.selection.contains(1));
        st.run_menu_command("File", "New Window");
        assert!(st.pending_new_window);
        st.folders.add(r"C:\tmp-include-test");
        let idx = st.folders.entries.len() - 1;
        let before = st.folders.entries[idx].include;
        st.toggle_folder_include(idx);
        assert_ne!(st.folders.entries[idx].include, before);
        st.folders.remove(r"C:\tmp-include-test");
    }

    #[test]
    fn select_result_updates_preview() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        assert!(!st.snapshot.results.is_empty());
        st.select_result(Some(0));
        assert!(st.preview.path.is_some());
        assert!(st.results_table.selection.contains(0));
    }

    #[test]
    fn results_tick_leaves_navigation_clean() {
        let host = Host::with_config(HostConfig {
            data_source: DataSourceKind::Stub,
            ..HostConfig::default()
        });
        let mut st = AppState::new(host);
        let nav = st.regions.count(RegionKind::Navigation);
        st.submit_query("theme");
        std::thread::sleep(Duration::from_millis(100));
        st.apply_host_tick();
        assert_eq!(st.regions.count(RegionKind::Navigation), nav);
        assert!(st.regions.count(RegionKind::TableBody) >= 1);
        assert!(!st.regions.is_dirty(RegionKind::Navigation));
    }
}
