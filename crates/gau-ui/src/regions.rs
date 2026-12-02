//! 区域失效：对齐 Argus `regions` / `notify_snapshot`。

use std::collections::HashMap;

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
}

#[derive(Debug, Default, Clone)]
pub struct RegionLedger {
    counts: HashMap<RegionKind, u64>,
    last_reasons: Vec<String>,
}

impl RegionLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self, kind: RegionKind, reason: &str) {
        *self.counts.entry(kind).or_insert(0) += 1;
        self.last_reasons
            .push(format!("{}:{}", kind.label(), reason));
        if self.last_reasons.len() > 32 {
            let drain = self.last_reasons.len() - 32;
            self.last_reasons.drain(0..drain);
        }
    }

    pub fn invalidate_many(&mut self, kinds: &[RegionKind], reason: &str) {
        for &k in kinds {
            self.invalidate(k, reason);
        }
    }

    pub fn count(&self, kind: RegionKind) -> u64 {
        self.counts.get(&kind).copied().unwrap_or(0)
    }

    pub fn last_reasons(&self) -> &[String] {
        &self.last_reasons
    }

    pub fn apply_tick(&mut self, outcome: &TickOutcome) {
        if outcome.query_changed {
            self.invalidate(RegionKind::Toolbar, "query");
        }
        if outcome.results_changed {
            self.invalidate(RegionKind::TableBody, "results");
            self.invalidate(RegionKind::Status, "match_count");
        }
        if outcome.status_changed {
            self.invalidate(RegionKind::Status, "source");
        }
    }

    pub fn apply_navigate(&mut self) {
        self.invalidate_many(
            &[
                RegionKind::Navigation,
                RegionKind::Page,
                RegionKind::TableBody,
            ],
            "navigate",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_tick_skips_navigation() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            query_changed: false,
            results_changed: true,
            status_changed: false,
        });
        assert!(ledger.count(RegionKind::TableBody) >= 1);
        assert_eq!(ledger.count(RegionKind::Navigation), 0);
        assert_eq!(ledger.count(RegionKind::Toolbar), 0);
    }

    #[test]
    fn query_invalidates_toolbar() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            query_changed: true,
            results_changed: true,
            status_changed: false,
        });
        assert!(ledger.count(RegionKind::Toolbar) >= 1);
        assert!(ledger.count(RegionKind::TableBody) >= 1);
    }
}
