// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Aevra Paper 2: user-provided artwork authorized for inclusion and distribution in Aevra.
//! These are the original SVG bytes; the local/private pack keeps its own separate cache.

macro_rules! assets {
    ($lookup:ident, $group:literal, $keys:ident, [$($name:literal),* $(,)?]) => {
        pub(crate) fn $lookup(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(include_str!(concat!("../assets/paper2/", $group, "/", $name, ".svg"))),)*
                _ => None,
            }
        }
        #[cfg(test)]
        const $keys: &[&str] = &[$($name),*];
    };
}

assets!(
    glyph,
    "icons",
    ICONS,
    [
        "accent",
        "arrow-left",
        "arrow-right",
        "arrow-up",
        "bolt",
        "brush",
        "calendar",
        "camera",
        "check",
        "chevron-right",
        "clock",
        "close",
        "cloud",
        "cloud-error",
        "cloud-local",
        "cloud-pinned",
        "cloud-syncing",
        "compare",
        "copy",
        "copy-path",
        "corner",
        "cut",
        "density",
        "dimensions",
        "drive",
        "explorer",
        "external",
        "eye-off",
        "feedback",
        "file-ext",
        "folder",
        "folder-back",
        "folder-front",
        "folder-lg-back",
        "folder-lg-front",
        "folder-lg-lip",
        "folder-lg-paper",
        "folder-plus",
        "font",
        "ft-archive",
        "ft-sheet",
        "ft-slides",
        "fullscreen",
        "fullscreen-exit",
        "globe",
        "grip",
        "history",
        "image",
        "info",
        "kf-desktop",
        "kf-documents",
        "kf-download",
        "kf-glyph-desktop",
        "kf-glyph-documents",
        "kf-glyph-download",
        "kf-glyph-music",
        "kf-glyph-pictures",
        "kf-glyph-videos",
        "kf-home",
        "kf-music",
        "kf-pictures",
        "kf-user",
        "kf-videos",
        "lens",
        "link",
        "link-badge-arrow",
        "link-badge-fill",
        "link-badge-frame",
        "lock",
        "menu",
        "more",
        "net-drive",
        "open",
        "open-with",
        "page-line",
        "paste",
        "pause",
        "phone",
        "pin",
        "play-badge",
        "plus",
        "power",
        "preview",
        "redo",
        "refresh",
        "rename",
        "restore",
        "search",
        "settings",
        "shelf",
        "sidebar",
        "sort",
        "split",
        "subfolders",
        "sun",
        "tab-new",
        "tab-open",
        "tabs-side",
        "tabs-top",
        "tag",
        "tag-mark",
        "tag-mark-inside",
        "terminal",
        "theme",
        "trash",
        "trash-full",
        "tray",
        "uac-shield-base",
        "uac-shield-blue",
        "uac-shield-gold",
        "unconnected",
        "undo",
        "update",
        "version-added",
        "version-conflict",
        "version-modified",
        "version-untracked",
        "view-columns",
        "view-flow",
        "view-grid",
        "view-list",
        "view-photos",
        "volume",
        "volume-muted",
        "warning",
        "win-close",
        "win-max",
        "win-min",
        "win-restore",
        "window",
        "window-start",
        "workspaces",
        "zip",
    ]
);

assets!(
    picture,
    "files",
    FILES,
    [
        "android",
        "app",
        "archive",
        "audio",
        "blank",
        "cad",
        "calendar",
        "code",
        "config",
        "contact",
        "csv",
        "data",
        "database",
        "disk",
        "doc",
        "ebook",
        "folder",
        "font",
        "installer",
        "key",
        "keynote",
        "layers",
        "library",
        "link",
        "log",
        "mail",
        "markdown",
        "model",
        "numbers",
        "partial",
        "pdf",
        "photo",
        "playlist",
        "raw",
        "registry",
        "script",
        "subtitle",
        "text",
        "torrent",
        "unknown",
        "vector",
        "video",
    ]
);

assets!(
    place,
    "places",
    PLACES,
    [
        "cloud",
        "desktop",
        "disc",
        "disc-empty",
        "documents",
        "download",
        "drive",
        "drive-usb",
        "home",
        "music",
        "phone",
        "pictures",
        "server",
        "server-ftp",
        "server-sftp",
        "server-webdav",
        "stick",
        "terminal",
        "user",
        "videos",
    ]
);

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{SvgRenderer, SvgSize};
    use std::sync::Arc;

    #[test]
    fn paper2_assets_are_static_safe_and_render_at_ui_size() {
        let renderer = SvgRenderer::new(Arc::new(crate::assets::Assets));
        let mut count = 0;
        for (category, names, lookup) in [
            ("icons", ICONS, glyph as fn(&str) -> Option<&'static str>),
            ("files", FILES, picture),
            ("places", PLACES, place),
        ] {
            for &name in names {
                let bytes = lookup(name).expect("listed artwork");
                assert!(bytes.len() < 4096, "{category}/{name}");
                let doc = roxmltree::Document::parse(bytes).unwrap();
                let root = doc.root_element();
                let view = root.attribute("viewBox").unwrap();
                let valid_view = match category {
                    "icons" => matches!(view, "0 0 16 16" | "0 0 10 16"),
                    "files" => view == "0 0 48 48",
                    _ => view == "0 0 24 24",
                };
                assert!(valid_view, "{category}/{name}: {view}");
                for node in doc.descendants().filter(roxmltree::Node::is_element) {
                    assert_eq!(
                        node.tag_name().namespace(),
                        Some("http://www.w3.org/2000/svg")
                    );
                    assert!(matches!(
                        node.tag_name().name(),
                        "svg"
                            | "path"
                            | "g"
                            | "rect"
                            | "circle"
                            | "ellipse"
                            | "defs"
                            | "linearGradient"
                            | "stop"
                    ));
                    for attr in node.attributes() {
                        assert!(
                            !attr.name().starts_with("on")
                                && !matches!(attr.name(), "href" | "style")
                        );
                        assert!(!attr.value().contains("://"));
                        assert!(
                            attr.value()
                                .split("url(")
                                .skip(1)
                                .all(|reference| reference.starts_with('#'))
                        );
                    }
                }
                let rendered = renderer
                    .render_parsed(
                        &renderer.parse_svg(bytes.as_bytes()).unwrap(),
                        SvgSize::ScaleFactor(2.0),
                    )
                    .unwrap();
                assert!(
                    rendered
                        .as_bytes(0)
                        .unwrap()
                        .chunks_exact(4)
                        .any(|p| p[3] > 0),
                    "empty {category}/{name}"
                );
                count += 1;
            }
        }
        assert_eq!(count, 195);
        assert!(glyph("../unknown").is_none());
    }
}
