//! 预览状态：选中路径的文本/元数据预览（P2：完整 handler 后接）。

#[derive(Debug, Clone, Default)]
pub struct PreviewState {
    pub path: Option<String>,
    pub kind: PreviewKind,
    pub text: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewKind {
    #[default]
    None,
    Text,
    Binary,
    Folder,
}

impl PreviewState {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn set_path(&mut self, path: impl Into<String>) {
        self.set_path_with_kind(path, false);
    }

    pub fn set_path_with_kind(&mut self, path: impl Into<String>, is_dir: bool) {
        let path = path.into();
        self.path = Some(path.clone());
        self.error = None;
        if is_dir || path.ends_with('\\') || path.ends_with('/') {
            self.kind = PreviewKind::Folder;
            self.text = format!("Folder\n{path}");
            return;
        }
        let ext = std::path::Path::new(&path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        const TEXT: &[&str] = &[
            "txt", "md", "rs", "toml", "json", "csv", "log", "yml", "yaml", "ini",
        ];
        if TEXT.contains(&ext.as_str()) {
            self.kind = PreviewKind::Text;
            match std::fs::read_to_string(&path) {
                Ok(s) => {
                    // 预览截断，避免大文件拖垮 UI。
                    self.text = s.chars().take(8_000).collect();
                }
                Err(e) => {
                    self.text.clear();
                    self.error = Some(e.to_string());
                }
            }
        } else {
            self.kind = PreviewKind::Binary;
            self.text = format!("Binary / unsupported preview · .{ext}");
        }
    }

    /// 选中结果路径；`None` 清空。
    pub fn select_optional(&mut self, path: Option<&str>) {
        self.select_optional_row(path, false);
    }

    pub fn select_optional_row(&mut self, path: Option<&str>, is_dir: bool) {
        match path {
            Some(p) if !p.is_empty() => self.set_path_with_kind(p, is_dir),
            _ => self.clear(),
        }
    }

    pub fn display_name(&self) -> Option<String> {
        self.path.as_ref().map(|p| {
            std::path::Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.clone())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_kind() {
        let mut p = PreviewState::default();
        p.set_path(r"C:\code\");
        assert_eq!(p.kind, PreviewKind::Folder);
        p.set_path_with_kind(r"C:\code\Argus", true);
        assert_eq!(p.kind, PreviewKind::Folder);
    }
}
