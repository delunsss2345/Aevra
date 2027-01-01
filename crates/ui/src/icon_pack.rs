// SPDX-License-Identifier: AGPL-3.0-only

//! Optional local icon pack: immutable for a process, and never loaded during rendering.
//! The public build has no third-party artwork. A matching user-owned pack beside the executable
//! overrides the embedded fallback, without uploading or rebuilding it.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

use base64::Engine as _;

include!(concat!(env!("OUT_DIR"), "/aevra_icon_pack.rs"));

const MAX_SVG_BYTES: u64 = 1024 * 1024;
const MAX_PACK_BYTES: usize = 8 * 1024 * 1024;
const SVG_NS: &str = "http://www.w3.org/2000/svg";
const PACK_DIR: &str = "aevra-icons";
type Pack = HashMap<&'static str, String>;
static LOCAL: OnceLock<Pack> = OnceLock::new();

/// Loads an optional user-owned icon pack once, before rendering begins. No path in a document
/// is used as a file path or network address. Missing or invalid assets retain the normal icon.
/// Restart the app after changing the pack.
pub fn initialize_local_pack() -> usize {
    LOCAL
        .get_or_init(|| {
            #[cfg(target_family = "wasm")]
            return Pack::new();
            #[cfg(not(target_family = "wasm"))]
            {
                let Some(root) = std::env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(|dir| dir.join(PACK_DIR)))
                else {
                    return Pack::new();
                };
                load_pack(&root)
            }
        })
        .len()
}

fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn load_pack(root: &Path) -> Pack {
    let mut pack = Pack::new();
    if !plain_dir(root) {
        return pack;
    }
    let mut total = 0;
    for &key in ALLOWED_KEYS {
        let Some((category, name)) = key.split_once('/') else {
            continue;
        };
        let dir = root.join(category);
        if !plain_dir(&dir) {
            continue;
        }
        let path = dir.join(format!("{name}.svg"));
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_SVG_BYTES {
            continue;
        }
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let mut svg = String::new();
        if file
            .take(MAX_SVG_BYTES + 1)
            .read_to_string(&mut svg)
            .is_err()
            || svg.len() as u64 > MAX_SVG_BYTES
            || total + svg.len() > MAX_PACK_BYTES
            || !valid_svg(&svg, category == "files")
        {
            log::warn!("ignoring invalid local Aevra icon: {key}");
            continue;
        }
        total += svg.len();
        pack.insert(key, svg);
    }
    pack
}

/// Bound embedded PNG dimensions before the renderer sees them. The importer emits only local
/// PNG data URLs; references to external images (including local files) are never accepted.
fn valid_png_url(value: &str) -> bool {
    let Some(data) = value.strip_prefix("data:image/png;base64,") else {
        return false;
    };
    let Some(header) = data.get(..32) else {
        return false;
    };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(header) else {
        return false;
    };
    if bytes.len() != 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return false;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (1..=1024).contains(&w) && (1..=1024).contains(&h)
}

/// Allow the small, static subset emitted by the importer. No script, text, CSS, filters, or
/// external resource references. Node, document and embedded image sizes are bounded.
fn valid_svg(svg: &str, file_picture: bool) -> bool {
    let Ok(doc) = roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions {
            nodes_limit: 4096,
            ..Default::default()
        },
    ) else {
        return false;
    };
    let root = doc.root_element();
    let view = if file_picture {
        "0 0 48 48"
    } else {
        "0 0 16 16"
    };
    let side = if file_picture { "48" } else { "16" };
    if !root.has_tag_name((SVG_NS, "svg"))
        || root.attribute("viewBox") != Some(view)
        || ["width", "height"]
            .into_iter()
            .any(|name| root.attribute(name).is_some_and(|v| v != side))
    {
        return false;
    }
    for node in doc.descendants().filter(roxmltree::Node::is_element) {
        let tag = node.tag_name();
        if tag.namespace() != Some(SVG_NS)
            || (tag.name() == "svg" && node != root)
            || !(matches!(
                tag.name(),
                "svg" | "defs" | "clipPath" | "path" | "g" | "use"
            ) || (file_picture && tag.name() == "image"))
        {
            return false;
        }
        for attribute in node.attributes() {
            let name = attribute.name();
            let value = attribute.value();
            if name.starts_with("on")
                || name == "style"
                || value
                    .split("url(")
                    .skip(1)
                    .any(|reference| !reference.starts_with('#'))
            {
                return false;
            }
            if name == "href"
                && !(value.starts_with('#')
                    || (file_picture && tag.name() == "image" && valid_png_url(value)))
            {
                return false;
            }
        }
    }
    true
}

fn svg_at(key: &str) -> Option<&'static str> {
    LOCAL
        .get()
        .and_then(|pack| pack.get(key))
        .map(String::as_str)
        .or_else(|| imported_svg(key))
}

/// A navigation glyph from the locally imported pack.
pub fn glyph(name: &str) -> Option<&'static [u8]> {
    svg_at(&format!("icons/{name}")).map(str::as_bytes)
}

/// A file picture from the locally imported pack.
pub fn picture(name: &str) -> Option<&'static str> {
    svg_at(&format!("files/{name}"))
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
    fn runtime_svg_accepts_only_bounded_local_static_art() {
        let valid = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0 L16 16"/></svg>"#;
        assert!(valid_svg(valid, false));
        assert!(!valid_svg(valid, true));
        assert!(!valid_svg(&valid.replace("<path", "<script"), false));
        for href in [
            "file:///C:/secret",
            "https://example.invalid/a.svg",
            "../other.svg",
        ] {
            let glyph = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><use href="{href}"/></svg>"#
            );
            assert!(!valid_svg(&glyph, false));
        }
        assert!(!valid_svg(
            &valid.replace("<path", "<path fill=\"url(https://example.invalid/a)\""),
            false
        ));
        assert!(!valid_png_url("data:image/png;base64,invalid"));
    }

    #[test]
    fn runtime_pack_only_loads_known_valid_assets_and_skips_missing() {
        let root = std::env::temp_dir().join(format!(
            "aevra-icon-pack-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("icons")).unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0 L16 16"/></svg>"#;
        fs::write(root.join("icons/kf-home.svg"), svg).unwrap();
        fs::write(root.join("icons/not-an-icon.svg"), svg).unwrap();
        fs::write(root.join("icons/kf-download.svg"), "<not-svg/>").unwrap();
        let pack = load_pack(&root);
        assert_eq!(pack.len(), 1);
        assert_eq!(pack.get("icons/kf-home").map(String::as_str), Some(svg));
        assert!(!pack.contains_key("icons/kf-download"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn runtime_supplied_pack_rasterizes_when_requested() {
        let Some(path) = std::env::var_os("AEVRA_TEST_ICON_PACK") else {
            return;
        };
        use gpui::{SvgRenderer, SvgSize};
        use std::sync::Arc;
        let pack = load_pack(Path::new(&path));
        assert_eq!(
            pack.len(),
            ALLOWED_KEYS.len(),
            "the supplied test pack should contain every mapped asset"
        );
        let renderer = SvgRenderer::new(Arc::new(crate::assets::Assets));
        for (key, svg) in pack {
            let parsed = renderer.parse_svg(svg.as_bytes()).unwrap();
            let image = renderer
                .render_parsed(&parsed, SvgSize::ScaleFactor(2.0))
                .unwrap();
            assert!(
                image.as_bytes(0).unwrap().chunks_exact(4).any(|p| p[3] > 0),
                "empty {key}"
            );
        }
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
