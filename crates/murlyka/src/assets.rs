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
    (
        "assets/cat-face-shadow.svg",
        include_bytes!("../assets/cat-face-shadow.svg"),
    ),
    (
        "assets/cat-face-ear-l-fill.svg",
        include_bytes!("../assets/cat-face-ear-l-fill.svg"),
    ),
    (
        "assets/cat-face-ear-l-line.svg",
        include_bytes!("../assets/cat-face-ear-l-line.svg"),
    ),
    (
        "assets/cat-face-ear-l-inner.svg",
        include_bytes!("../assets/cat-face-ear-l-inner.svg"),
    ),
    (
        "assets/cat-face-ear-r-fill.svg",
        include_bytes!("../assets/cat-face-ear-r-fill.svg"),
    ),
    (
        "assets/cat-face-ear-r-line.svg",
        include_bytes!("../assets/cat-face-ear-r-line.svg"),
    ),
    (
        "assets/cat-face-ear-r-inner.svg",
        include_bytes!("../assets/cat-face-ear-r-inner.svg"),
    ),
    (
        "assets/cat-face-head-fill.svg",
        include_bytes!("../assets/cat-face-head-fill.svg"),
    ),
    (
        "assets/cat-face-head-line.svg",
        include_bytes!("../assets/cat-face-head-line.svg"),
    ),
    (
        "assets/cat-face-blush.svg",
        include_bytes!("../assets/cat-face-blush.svg"),
    ),
    (
        "assets/cat-face-eyes-white.svg",
        include_bytes!("../assets/cat-face-eyes-white.svg"),
    ),
    (
        "assets/cat-face-eyes-line.svg",
        include_bytes!("../assets/cat-face-eyes-line.svg"),
    ),
    (
        "assets/cat-face-pupil-l.svg",
        include_bytes!("../assets/cat-face-pupil-l.svg"),
    ),
    (
        "assets/cat-face-pupil-r.svg",
        include_bytes!("../assets/cat-face-pupil-r.svg"),
    ),
    (
        "assets/cat-face-eyes-closed.svg",
        include_bytes!("../assets/cat-face-eyes-closed.svg"),
    ),
    (
        "assets/cat-face-nose.svg",
        include_bytes!("../assets/cat-face-nose.svg"),
    ),
    (
        "assets/cat-face-mouth.svg",
        include_bytes!("../assets/cat-face-mouth.svg"),
    ),
    (
        "assets/cat-face-whiskers-l.svg",
        include_bytes!("../assets/cat-face-whiskers-l.svg"),
    ),
    (
        "assets/cat-face-whiskers-r.svg",
        include_bytes!("../assets/cat-face-whiskers-r.svg"),
    ),
    (
        "assets/cat-face-arcs.svg",
        include_bytes!("../assets/cat-face-arcs.svg"),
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

    /// Every layer of the record-screen cat face, in paint order.
    const CAT_FACE_LAYERS: &[&str] = &[
        "assets/cat-face-shadow.svg",
        "assets/cat-face-ear-l-fill.svg",
        "assets/cat-face-ear-l-line.svg",
        "assets/cat-face-ear-l-inner.svg",
        "assets/cat-face-ear-r-fill.svg",
        "assets/cat-face-ear-r-line.svg",
        "assets/cat-face-ear-r-inner.svg",
        "assets/cat-face-head-fill.svg",
        "assets/cat-face-head-line.svg",
        "assets/cat-face-blush.svg",
        "assets/cat-face-eyes-white.svg",
        "assets/cat-face-eyes-line.svg",
        "assets/cat-face-pupil-l.svg",
        "assets/cat-face-pupil-r.svg",
        "assets/cat-face-eyes-closed.svg",
        "assets/cat-face-nose.svg",
        "assets/cat-face-mouth.svg",
        "assets/cat-face-whiskers-l.svg",
        "assets/cat-face-whiskers-r.svg",
        "assets/cat-face-arcs.svg",
    ];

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
        assert_eq!(listed.len(), 5 + CAT_FACE_LAYERS.len());
        assert_eq!(
            assets.list("assets/").expect("list all").len(),
            ASSETS.len()
        );
    }

    #[test]
    fn cat_face_layers_cover_every_asset_and_share_the_view_box() {
        let assets = Assets;
        let listed = assets
            .list("assets/cat-face-")
            .expect("list cat face assets");
        assert_eq!(listed.len(), CAT_FACE_LAYERS.len());
        for path in CAT_FACE_LAYERS {
            let bytes = assets
                .load(path)
                .expect("asset load succeeds")
                .expect("cat face layer is embedded");
            let text = std::str::from_utf8(&bytes).expect("svg is utf-8");
            assert!(
                text.contains(r#"viewBox="0 0 160 118""#),
                "{path} must use the shared cat face view box"
            );
        }
    }
}
