//! 无 GPUI 的桌面状态机（headless / 单测）；窗口渲染见 `view`（Windows）。

use std::time::Duration;

use gau_host::{config_dir, settings_path, Host, SortColumn, UiSnapshot};

use crate::a11y::A11yAnnouncer;
use crate::caption::CaptionLayout;
use crate::dialogs::DialogHost;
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
    /// 兼容 Windows view：解析后的界面是否中文。
    pub zh: bool,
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
        Self {
            page: Page::Search,
            theme,
            locale_pref,
            draft_query: snapshot.query.clone(),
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
            zh,
        }
    }

    pub fn locale(&self) -> Locale {
        self.locale_pref.resolve()
    }

    pub fn tr(&self, key: &str) -> &'static str {
        t(self.locale(), key)
    }

    pub fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.presence.navigate(page);
        self.a11y.announce_page(page, self.zh);
        self.regions.apply_navigate();
        self.status = format!("page · {}", page.id());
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
        self.host.set_query(q);
        self.regions.invalidate(RegionKind::Toolbar, "edit");
        self.apply_host_tick();
    }

    /// 键入搜索（真输入路径；对齐 Input 缓冲）。
    pub fn type_search_char(&mut self, ch: char) {
        self.search.insert_char(ch);
        self.draft_query = self.search.text.clone();
        self.host.set_query(&self.search.text);
        self.regions.invalidate(RegionKind::Toolbar, "type");
    }

    pub fn search_backspace(&mut self) {
        self.search.backspace();
        self.draft_query = self.search.text.clone();
        self.host.set_query(&self.search.text);
        self.regions.invalidate(RegionKind::Toolbar, "backspace");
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
                self.preview.select_optional(Some(r.path.as_str()));
                self.a11y.announce_selection(
                    &r.name,
                    &r.path,
                    i,
                    self.snapshot.results.len(),
                );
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
