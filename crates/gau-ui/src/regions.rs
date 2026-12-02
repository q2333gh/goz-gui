//! 区域失效：对齐 Argus `regions` / `notify_snapshot`。
//!
//! [`RegionCache`] 跟踪 dirty 集合与 generation；replay 时比对
//! `last_replayed`，避免无关区域（如 Navigation）随结果/流量刷新。

use std::collections::{HashMap, HashSet};

use gau_host::TickOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Toolbar,
    Navigation,
    TableBody,
    Status,
    Page,
}

impl RegionKind {
    pub fn label(self) -> &'static str {
        match self {
            RegionKind::Toolbar => "toolbar",
            RegionKind::Navigation => "navigation",
            RegionKind::TableBody => "table_body",
            RegionKind::Status => "status",
            RegionKind::Page => "page",
        }
    }

    pub const ALL: &'static [RegionKind] = &[
        RegionKind::Toolbar,
        RegionKind::Navigation,
        RegionKind::TableBody,
        RegionKind::Status,
        RegionKind::Page,
    ];
}

/// 区域缓存账本：dirty · generations · last_replayed。
#[derive(Debug, Default, Clone)]
pub struct RegionCache {
    dirty: HashSet<RegionKind>,
    generations: HashMap<RegionKind, u64>,
    last_replayed: HashMap<RegionKind, u64>,
    last_reasons: Vec<String>,
}

impl RegionCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_dirty(&mut self, kind: RegionKind, reason: &str) {
        self.dirty.insert(kind);
        *self.generations.entry(kind).or_insert(0) += 1;
        self.last_reasons
            .push(format!("{}:{}", kind.label(), reason));
        if self.last_reasons.len() > 32 {
            let drain = self.last_reasons.len() - 32;
            self.last_reasons.drain(0..drain);
        }
    }

    pub fn mark_dirty_many(&mut self, kinds: &[RegionKind], reason: &str) {
        for &k in kinds {
            self.mark_dirty(k, reason);
        }
    }

    /// 兼容旧 RegionLedger API。
    pub fn invalidate(&mut self, kind: RegionKind, reason: &str) {
        self.mark_dirty(kind, reason);
    }

    pub fn invalidate_many(&mut self, kinds: &[RegionKind], reason: &str) {
        self.mark_dirty_many(kinds, reason);
    }

    /// 取出并清空 dirty 集合。
    pub fn take_dirty(&mut self) -> HashSet<RegionKind> {
        std::mem::take(&mut self.dirty)
    }

    pub fn is_dirty(&self, kind: RegionKind) -> bool {
        self.dirty.contains(&kind)
    }

    pub fn generation(&self, kind: RegionKind) -> u64 {
        self.generations.get(&kind).copied().unwrap_or(0)
    }

    /// 失效次数（= generation），供 smoke / 状态栏。
    pub fn count(&self, kind: RegionKind) -> u64 {
        self.generation(kind)
    }

    pub fn last_replayed(&self, kind: RegionKind) -> u64 {
        self.last_replayed.get(&kind).copied().unwrap_or(0)
    }

    /// generation 超前于 last_replayed 时需 replay。
    pub fn should_replay(&self, kind: RegionKind) -> bool {
        self.generation(kind) > self.last_replayed(kind)
    }

    pub fn mark_replayed(&mut self, kind: RegionKind) {
        let gen = self.generation(kind);
        self.last_replayed.insert(kind, gen);
        self.dirty.remove(&kind);
    }

    pub fn last_reasons(&self) -> &[String] {
        &self.last_reasons
    }

    /// Soft arch：results/status 不碰 Navigation；query → Toolbar。
    pub fn apply_tick(&mut self, outcome: &TickOutcome) {
        if outcome.query_changed {
            self.mark_dirty(RegionKind::Toolbar, "query");
        }
        if outcome.results_changed {
            self.mark_dirty(RegionKind::TableBody, "results");
            self.mark_dirty(RegionKind::Status, "match_count");
        }
        if outcome.status_changed {
            self.mark_dirty(RegionKind::Status, "source");
        }
    }

    pub fn apply_navigate(&mut self) {
        self.mark_dirty_many(
            &[
                RegionKind::Navigation,
                RegionKind::Page,
                RegionKind::TableBody,
            ],
            "navigate",
        );
    }
}

/// 旧名别名。
pub type RegionLedger = RegionCache;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_tick_skips_navigation() {
        let mut cache = RegionCache::new();
        cache.apply_tick(&TickOutcome {
            query_changed: false,
            results_changed: true,
            status_changed: false,
        });
        assert!(cache.count(RegionKind::TableBody) >= 1);
        assert!(cache.is_dirty(RegionKind::TableBody));
        assert_eq!(cache.count(RegionKind::Navigation), 0);
        assert!(!cache.is_dirty(RegionKind::Navigation));
        assert_eq!(cache.count(RegionKind::Toolbar), 0);
    }

    #[test]
    fn query_invalidates_toolbar() {
        let mut cache = RegionCache::new();
        cache.apply_tick(&TickOutcome {
            query_changed: true,
            results_changed: true,
            status_changed: false,
        });
        assert!(cache.count(RegionKind::Toolbar) >= 1);
        assert!(cache.count(RegionKind::TableBody) >= 1);
        assert_eq!(cache.count(RegionKind::Navigation), 0);
    }

    #[test]
    fn take_dirty_and_should_replay() {
        let mut cache = RegionCache::new();
        cache.mark_dirty(RegionKind::Status, "test");
        assert!(cache.should_replay(RegionKind::Status));
        let dirty = cache.take_dirty();
        assert!(dirty.contains(&RegionKind::Status));
        assert!(!cache.is_dirty(RegionKind::Status));
        // generation still ahead until mark_replayed
        assert!(cache.should_replay(RegionKind::Status));
        cache.mark_replayed(RegionKind::Status);
        assert!(!cache.should_replay(RegionKind::Status));
        assert_eq!(
            cache.generation(RegionKind::Status),
            cache.last_replayed(RegionKind::Status)
        );
    }

    #[test]
    fn traffic_status_alone_skips_navigation() {
        let mut cache = RegionCache::new();
        cache.apply_tick(&TickOutcome {
            query_changed: false,
            results_changed: false,
            status_changed: true,
        });
        assert!(cache.is_dirty(RegionKind::Status));
        assert!(!cache.is_dirty(RegionKind::Navigation));
        assert!(!cache.is_dirty(RegionKind::Toolbar));
    }

    #[test]
    fn reasons_cap_at_32() {
        let mut cache = RegionCache::new();
        for i in 0..40 {
            cache.mark_dirty(RegionKind::Status, &format!("r{i}"));
        }
        assert_eq!(cache.last_reasons().len(), 32);
        assert!(cache.last_reasons()[0].contains("r8"));
        assert!(cache.last_reasons().last().unwrap().contains("r39"));
    }
}
