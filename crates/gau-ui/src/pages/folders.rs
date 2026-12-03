//! Folders 页：索引根路径列表（简化 Everything 文件夹面）。

use std::path::{Path, PathBuf};

use super::csv_util::{parse_records, write_records};

pub const FOLDERS_FILE: &str = "Folders.csv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: String,
    pub include: bool,
}

impl FolderEntry {
    pub fn new(path: impl Into<String>, include: bool) -> Self {
        Self {
            path: path.into(),
            include,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FoldersList {
    pub entries: Vec<FolderEntry>,
}

impl FoldersList {
    pub fn path_in(dir: &Path) -> PathBuf {
        dir.join(FOLDERS_FILE)
    }

    pub fn load(dir: &Path) -> Self {
        let path = Self::path_in(dir);
        let Ok(text) = std::fs::read_to_string(&path) else {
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
            .is_some_and(|h| h.eq_ignore_ascii_case("Path"))
        {
            start = 1;
        }
        for row in records.into_iter().skip(start) {
            let path = row.first().cloned().unwrap_or_default();
            if path.is_empty() {
                continue;
            }
            let include = row
                .get(1)
                .map(|s| s != "0" && !s.eq_ignore_ascii_case("false"))
                .unwrap_or(true);
            entries.push(FolderEntry { path, include });
        }
        Self { entries }
    }

    pub fn to_csv(&self) -> String {
        let rows: Vec<Vec<String>> = self
            .entries
            .iter()
            .map(|e| vec![e.path.clone(), if e.include { "1" } else { "0" }.into()])
            .collect();
        write_records(&["Path", "Include"], &rows)
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(Self::path_in(dir), self.to_csv())
    }

    pub fn add(&mut self, path: impl Into<String>) {
        let path = path.into();
        if self.entries.iter().any(|e| e.path == path) {
            return;
        }
        self.entries.push(FolderEntry::new(path, true));
    }

    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|e| e.path != path);
    }

    pub fn toggle_include(&mut self, idx: usize) -> Option<bool> {
        let e = self.entries.get_mut(idx)?;
        e.include = !e.include;
        Some(e.include)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_roundtrip() {
        let mut list = FoldersList::default();
        list.add(r"C:\code");
        list.add(r"D:\data");
        let parsed = FoldersList::from_csv(&list.to_csv());
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].path, r"C:\code");
    }
}
