// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Aevra Paper: the user-provided 39 original SVGs, authorized for inclusion in Aevra.
//! The 38 drawings which are byte-identical to Paper 2 share its embedded asset bytes.
//! Other icon names deliberately fall back to the application's original built-in art.

pub(crate) const GLYPHS: &[&str] = &[
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "check",
    "chevron-right",
    "clock",
    "close",
    "copy",
    "feedback",
    "file-ext",
    "folder",
    "history",
    "kf-documents",
    "kf-download",
    "kf-user",
    "lock",
    "more",
    "plus",
    "redo",
    "refresh",
    "rename",
    "search",
    "settings",
    "sidebar",
    "tag",
    "trash",
    "undo",
    "view-columns",
    "view-grid",
    "view-list",
    "view-photos",
    "volume-muted",
];
const SHARED_PICTURES: &[&str] = &["folder", "keynote", "numbers", "photo", "text", "video"];
const UNKNOWN: &str = include_str!("../assets/paper/files/unknown.svg");

pub(crate) fn glyph(name: &str) -> Option<&'static str> {
    // Compile-time sorted, exact names only; no allocation or hashing on the render path.
    GLYPHS
        .binary_search(&name)
        .ok()
        .and_then(|_| crate::paper2::glyph(name))
}

pub(crate) fn picture(name: &str) -> Option<&'static str> {
    if name == "unknown" {
        Some(UNKNOWN)
    } else {
        SHARED_PICTURES
            .binary_search(&name)
            .ok()
            .and_then(|_| crate::paper2::picture(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{SvgRenderer, SvgSize};
    use std::sync::Arc;

    #[test]
    fn paper_uses_exact_shared_artwork_and_its_distinct_unknown() {
        let renderer = SvgRenderer::new(Arc::new(crate::assets::Assets));
        assert_eq!(GLYPHS.len(), 32);
        assert_eq!(SHARED_PICTURES.len(), 6);
        for name in GLYPHS {
            assert_eq!(glyph(name), crate::paper2::glyph(name));
        }
        for name in SHARED_PICTURES {
            assert_eq!(picture(name), crate::paper2::picture(name));
        }
        assert_ne!(picture("unknown"), crate::paper2::picture("unknown"));
        let raster = renderer
            .render_parsed(
                &renderer.parse_svg(UNKNOWN.as_bytes()).unwrap(),
                SvgSize::ScaleFactor(2.0),
            )
            .unwrap();
        assert!(
            raster
                .as_bytes(0)
                .unwrap()
                .chunks_exact(4)
                .any(|p| p[3] > 0)
        );
        assert!(glyph("win-max").is_none());
        assert!(picture("pdf").is_none());
        assert!(picture("../unknown").is_none());
    }
}
