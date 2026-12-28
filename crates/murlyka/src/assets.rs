//! Embedded SVG artwork for the window, served through GPUI's asset source.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// SVG files compiled into the binary, keyed by asset path.
const ASSETS: &[(&str, &[u8])] = &[
    (
        "assets/brand-cat.svg",
        include_bytes!("../assets/brand-cat.svg"),
    ),
    (
        "assets/microphone.svg",
        include_bytes!("../assets/microphone.svg"),
    ),
    (
        "assets/chevron.svg",
        include_bytes!("../assets/chevron.svg"),
    ),
    (
        "assets/keyboard.svg",
        include_bytes!("../assets/keyboard.svg"),
    ),
    (
        "assets/mic-off.svg",
        include_bytes!("../assets/mic-off.svg"),
    ),
    (
        "assets/cloud-error.svg",
        include_bytes!("../assets/cloud-error.svg"),
    ),
    (
        "assets/cat-shadow.svg",
        include_bytes!("../assets/cat-shadow.svg"),
    ),
    (
        "assets/cat-fill.svg",
        include_bytes!("../assets/cat-fill.svg"),
    ),
    (
        "assets/cat-ear.svg",
        include_bytes!("../assets/cat-ear.svg"),
    ),
    (
        "assets/cat-line.svg",
        include_bytes!("../assets/cat-line.svg"),
    ),
    (
        "assets/cat-muted.svg",
        include_bytes!("../assets/cat-muted.svg"),
    ),
];

/// Asset source backed only by the embedded SVG files.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ASSETS
            .iter()
            .find(|(asset_path, _)| *asset_path == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ASSETS
            .iter()
            .filter(|(asset_path, _)| asset_path.starts_with(path))
            .map(|(asset_path, _)| SharedString::from(*asset_path))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_load_and_list() {
        let assets = Assets;
        for (path, bytes) in ASSETS {
            let loaded = assets
                .load(path)
                .expect("asset load succeeds")
                .expect("asset is present");
            assert_eq!(loaded.as_ref(), *bytes, "asset {path}");
            assert!(!bytes.is_empty(), "asset {path} must not be empty");
        }
        assert!(
            assets
                .load("assets/missing.svg")
                .expect("load missing")
                .is_none()
        );
        let listed = assets.list("assets/cat-").expect("list assets");
        assert_eq!(listed.len(), 5);
        assert_eq!(
            assets.list("assets/").expect("list all").len(),
            ASSETS.len()
        );
    }
}
