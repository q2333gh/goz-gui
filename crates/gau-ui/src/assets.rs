//! 侧栏图标：`resources/icons/` → GPUI `AssetSource`（Windows）。

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

const STROKE_WIDTH: &str = "1.875";

macro_rules! icon_bytes {
    ($file:literal) => {
        include_bytes!(concat!("../../../resources/icons/", $file))
    };
}

const ICONS: &[(&str, &[u8])] = &[
    ("icons/search.svg", icon_bytes!("search.svg")),
    ("icons/folders.svg", icon_bytes!("folders.svg")),
    ("icons/filters.svg", icon_bytes!("filters.svg")),
    ("icons/bookmarks.svg", icon_bytes!("bookmarks.svg")),
    ("icons/settings.svg", icon_bytes!("settings.svg")),
];

fn restyle(svg: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(svg)
        .replacen(
            "stroke-width=\"2\"",
            &format!("stroke-width=\"{STROKE_WIDTH}\""),
            1,
        )
        .into_bytes()
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        for (name, bytes) in ICONS {
            if path == *name {
                return Ok(Some(Cow::Owned(restyle(bytes))));
            }
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let prefix = path.trim_end_matches('/');
        Ok(ICONS
            .iter()
            .map(|(name, _)| SharedString::from(*name))
            .filter(|name| prefix.is_empty() || name.starts_with(prefix))
            .collect())
    }
}
