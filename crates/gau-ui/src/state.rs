//! 无 GPUI 的桌面状态机（headless / 单测）；窗口渲染见 `view`（Windows）。

use std::time::Duration;

use gau_host::{Host, SortColumn, UiSnapshot};

use crate::nav::Page;
use crate::regions::{RegionKind, RegionLedger};
use crate::tables::VirtualTableState;
use crate::theme::ThemeMode;

#[derive(Clone)]
pub struct AppState {
    pub page: Page,
    pub theme: ThemeMode,
    pub snapshot: UiSnapshot,
    pub host: Host,
    pub regions: RegionLedger,
    pub results_table: VirtualTableState,
    pub draft_query: String,
    pub selected: Option<usize>,
    pub status: String,
    pub zh: bool,
}

impl AppState {
    pub fn new(host: Host) -> Self {
        let snapshot = host.snapshot();
        let cfg = host.config();
        let theme = ThemeMode::parse(&cfg.theme).unwrap_or(ThemeMode::Light);
        let zh = cfg.locale.eq_ignore_ascii_case("zh")
            || cfg.locale.eq_ignore_ascii_case("zh-cn")
            || cfg.locale.eq_ignore_ascii_case("zh-Hans");
        Self {
            page: Page::Search,
            theme,
            draft_query: snapshot.query.clone(),
            snapshot,
            host,
            regions: RegionLedger::new(),
            results_table: VirtualTableState::default(),
            selected: None,
            status: "ready".into(),
            zh,
        }
    }

    pub fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.regions.apply_navigate();
        self.status = format!("page · {}", page.id());
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.cycle();
        self.host.set_theme(self.theme.as_str());
        self.snapshot = self.host.snapshot();
        self.regions.invalidate(RegionKind::Page, "theme");
        self.status = format!("theme · {}", self.theme.as_str());
    }

    pub fn apply_host_tick(&mut self) {
        let outcome = self.host.tick();
        if outcome.query_changed || outcome.results_changed || outcome.status_changed {
            self.snapshot = self.host.snapshot();
            self.regions.apply_tick(&outcome);
            self.status = format!(
                "{} · {} matches · {} ms · {}",
                self.snapshot.active_source.as_str(),
                self.snapshot.match_count,
                self.snapshot.search_ms,
                self.snapshot.source_detail
            );
        }
    }

    pub fn submit_query(&mut self, q: &str) {
        self.draft_query = q.to_string();
        self.host.set_query(q);
        self.regions.invalidate(RegionKind::Toolbar, "edit");
        self.apply_host_tick();
    }

    pub fn set_sort(&mut self, col: SortColumn) {
        self.host.set_sort(col);
        self.snapshot = self.host.snapshot();
        self.regions.invalidate(RegionKind::TableBody, "sort");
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
    format!(
        "page={} matches={} theme={} toolbar={} table={} nav={}",
        desktop.page.id(),
        desktop.snapshot.match_count,
        desktop.theme.as_str(),
        desktop.regions.count(RegionKind::Toolbar),
        desktop.regions.count(RegionKind::TableBody),
        desktop.regions.count(RegionKind::Navigation),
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
}
