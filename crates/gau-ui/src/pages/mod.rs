//! 侧栏页状态模型（Folders / Filters / Bookmarks / Settings / Preview）。
//!
//! CSV 与 Everything 兼容文件名：`Bookmarks.csv`、`Filters.csv`；落在宿主配置目录。

pub mod bookmarks;
mod csv_util;
pub mod filters;
pub mod folders;
pub mod preview;
pub mod settings;

pub use bookmarks::{BookmarkEntry, BookmarksList, BOOKMARKS_FILE};
pub use filters::{FilterEntry, FiltersList, FILTERS_FILE};
pub use folders::{FolderEntry, FoldersList, FOLDERS_FILE};
pub use preview::PreviewState;
pub use settings::SettingsModel;
