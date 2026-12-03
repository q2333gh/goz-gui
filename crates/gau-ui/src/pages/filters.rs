//! Filters.csv（Everything 兼容：Name,Search）。

use std::path::{Path, PathBuf};

use super::csv_util::{parse_records, write_records};

pub const FILTERS_FILE: &str = "Filters.csv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterEntry {
    pub name: String,
    pub search: String,
}

#[derive(Debug, Clone, Default)]
pub struct FiltersList {
    pub entries: Vec<FilterEntry>,
}

impl FiltersList {
    pub fn path_in(dir: &Path) -> PathBuf {
        dir.join(FILTERS_FILE)
    }

    pub fn load(dir: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(Self::path_in(dir)) else {
            return Self::default();
        };
        Self::from_csv(&text)
    }

    pub fn from_csv(text: &str) -> Self {
        let records = parse_records(text);
        let mut entries = Vec::new();
        let mut start = 0;
        if records
            .first()
            .and_then(|r| r.first())
            .is_some_and(|h| h.eq_ignore_ascii_case("Name"))
        {
            start = 1;
        }
        for row in records.into_iter().skip(start) {
            let name = row.first().cloned().unwrap_or_default();
            let search = row.get(1).cloned().unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            entries.push(FilterEntry { name, search });
        }
        Self { entries }
    }

    pub fn to_csv(&self) -> String {
        let rows: Vec<Vec<String>> = self
            .entries
            .iter()
            .map(|e| vec![e.name.clone(), e.search.clone()])
            .collect();
        write_records(&["Name", "Search"], &rows)
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(Self::path_in(dir), self.to_csv())
    }

    pub fn add(&mut self, name: impl Into<String>, search: impl Into<String>) {
        self.entries.push(FilterEntry {
            name: name.into(),
            search: search.into(),
        });
    }

    pub fn remove_at(&mut self, idx: usize) {
        if idx < self.entries.len() {
            self.entries.remove(idx);
        }
    }

    pub fn update_search(&mut self, idx: usize, search: impl Into<String>) -> bool {
        if let Some(e) = self.entries.get_mut(idx) {
            e.search = search.into();
            true
        } else {
            false
        }
    }

    pub fn apply_search(&self, idx: usize) -> Option<&str> {
        self.entries.get(idx).map(|e| e.search.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_filter_search() {
        let mut list = FiltersList::default();
        list.add("Audio", "ext:mp3;wav");
        assert_eq!(list.apply_search(0), Some("ext:mp3;wav"));
    }
}
