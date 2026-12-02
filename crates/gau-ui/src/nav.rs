//! 侧栏页：Search / Folders / Filters / Bookmarks / Settings。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Page {
    #[default]
    Search,
    Folders,
    Filters,
    Bookmarks,
    Settings,
}

impl Page {
    pub const SIDEBAR: &'static [Page] = &[
        Page::Search,
        Page::Folders,
        Page::Filters,
        Page::Bookmarks,
        Page::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Page::Search => "Search",
            Page::Folders => "Folders",
            Page::Filters => "Filters",
            Page::Bookmarks => "Bookmarks",
            Page::Settings => "Settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Page::Search => "Search",
            Page::Folders => "Folders",
            Page::Filters => "Filters",
            Page::Bookmarks => "Bookmarks",
            Page::Settings => "Settings",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Page::Search => "搜索",
            Page::Folders => "文件夹",
            Page::Filters => "筛选",
            Page::Bookmarks => "书签",
            Page::Settings => "设置",
        }
    }

    pub fn icon_path(self) -> &'static str {
        match self {
            Page::Search => "icons/search.svg",
            Page::Folders => "icons/folders.svg",
            Page::Filters => "icons/filters.svg",
            Page::Bookmarks => "icons/bookmarks.svg",
            Page::Settings => "icons/settings.svg",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Page::Search => "⌕",
            Page::Folders => "▤",
            Page::Filters => "☰",
            Page::Bookmarks => "☆",
            Page::Settings => "⚙",
        }
    }
}
