// SPDX-License-Identifier: AGPL-3.0-only

//! Build-time opt-in icon pack. Original Arke icons remain the fallback.
//! Third-party artwork is not checked into the source repository.

include!(concat!(env!("OUT_DIR"), "/aevra_icon_pack.rs"));

/// A navigation glyph from the locally imported pack.
pub fn glyph(name: &str) -> Option<&'static [u8]> {
    imported_svg(&format!("icons/{name}")).map(str::as_bytes)
}

/// A file picture from the locally imported pack.
pub fn picture(name: &str) -> Option<&'static str> {
    imported_svg(&format!("files/{name}"))
}

/// Preserve the 16-unit grid expected for the compact file-icon view.
pub fn file_svg(name: &str, small: bool) -> Option<String> {
    let original = picture(name)?;
    if small {
        Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\"><g transform=\"scale(0.3333333333)\">{original}</g></svg>"
        ))
    } else {
        Some(original.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_assets_fall_back() {
        assert!(glyph("not-an-icon").is_none());
        assert!(picture("../not-a-file").is_none());
    }

    #[test]
    fn supplied_icons_rasterize_when_present() {
        use gpui::{SvgRenderer, SvgSize};
        use std::sync::Arc;

        let renderer = SvgRenderer::new(Arc::new(crate::assets::Assets));
        for key in IMPORTED_KEYS {
            let bytes = imported_svg(key).unwrap().as_bytes();
            if let Some(name) = key.strip_prefix("icons/") {
                let loaded =
                    gpui::AssetSource::load(&crate::assets::Assets, &format!("icons/{name}.svg"))
                        .unwrap()
                        .unwrap();
                assert_eq!(
                    loaded.as_ref(),
                    bytes,
                    "asset source must select the imported glyph"
                );
            }
            let svg = renderer.parse_svg(bytes).unwrap();
            let image = renderer
                .render_parsed(&svg, SvgSize::ScaleFactor(2.0))
                .unwrap();
            assert!(
                image
                    .as_bytes(0)
                    .unwrap()
                    .chunks_exact(4)
                    .any(|pixel| pixel[3] > 0),
                "empty asset: {key}"
            );
        }
    }
}
