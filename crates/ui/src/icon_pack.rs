// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Optional local icon pack: immutable for a process, and never loaded during rendering.
//! The public build has no third-party artwork. A matching user-owned pack beside the executable
//! overrides the embedded fallback, without uploading or rebuilding it.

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
const PACK_MAGIC: &[u8] = b"AEVRAICON1\0";
const MAX_CACHE_BYTES: usize = MAX_PACK_BYTES + 16 * 1024;
// The generated indices cover precisely the allowlist and stay identical for both
// cold loading and hot rendering. A missing entry falls through to embedded art.
struct Pack([Option<String>; ALLOWED_KEYS.len()]);

impl Pack {
    fn new() -> Self {
        Self(std::array::from_fn(|_| None))
    }

    fn len(&self) -> usize {
        self.0.iter().filter(|asset| asset.is_some()).count()
    }
}

fn key_index(key: &str) -> Option<usize> {
    if let Some(name) = key.strip_prefix("icons/") {
        glyph_index(name)
    } else {
        picture_index(key.strip_prefix("files/")?)
    }
}

/// The selectable artwork sets. Paper 2 is the default for a fresh installation.
/// The optional local/private pack is only read when Original is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Artwork {
    /// Original built-in icons, overridden by a user-installed local pack if present.
    Original,
    /// The original 39-asset Paper set.
    Paper,
    /// The complete 195-asset Paper 2 set.
    #[default]
    Paper2,
}

// Prepared on a startup worker, installed once before the first frame. Keeping the choice
// immutable preserves GPUI's asset keys and the rendered file-icon cache.
/// The pack prepared on a startup worker, before any icon is painted.
pub struct PreparedPack {
    artwork: Artwork,
    local: Option<Pack>,
}

impl PreparedPack {
    /// If startup settings could not be read before the first window, use the embedded default.
    pub fn fallback() -> Self {
        Self {
            artwork: Artwork::default(),
            local: None,
        }
    }
}

static SELECTED: OnceLock<PreparedPack> = OnceLock::new();

/// Resolve the requested artwork on a startup worker. The built-in sets need no icon disk reads;
/// the optional private pack is loaded only for the original Aevra choice.
pub fn prepare(artwork: Artwork) -> PreparedPack {
    if artwork != Artwork::Original {
        return PreparedPack {
            artwork,
            local: None,
        };
    }
    #[cfg(target_family = "wasm")]
    return PreparedPack {
        artwork,
        local: None,
    };
    #[cfg(not(target_family = "wasm"))]
    {
        let local = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(PACK_DIR)))
            .map(|root| load_pack(&root));
        PreparedPack { artwork, local }
    }
}

/// Install the startup choice. Later settings changes take effect on the next app launch.
pub fn initialize(pack: PreparedPack) -> usize {
    SELECTED
        .get_or_init(|| pack)
        .local
        .as_ref()
        .map_or(0, Pack::len)
}

/// The active immutable artwork. Before startup installs its choice, render source fallbacks.
pub fn selected_artwork() -> Artwork {
    SELECTED
        .get()
        .map_or(Artwork::Original, |pack| pack.artwork)
}

/// The built-in Paper 2 artwork is selected for this process.
pub fn is_paper2() -> bool {
    selected_artwork() == Artwork::Paper2
}

/// Paper 2's full-color place picture, when selected.
pub(crate) fn place(name: &str) -> Option<&'static str> {
    is_paper2().then(|| crate::paper2::place(name)).flatten()
}

fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn load_pack(root: &Path) -> Pack {
    let mut pack = Pack::new();
    if !plain_dir(root) {
        return pack;
    }
    // The importer writes a compact, single-read cache. Fall back to individual SVGs for
    // hand-authored packs or older exports.
    if let Some(cached) = read_cache(&root.join("pack.bin")) {
        return cached;
    }
    let mut total = 0;
    let icons_dir = plain_dir(&root.join("icons"));
    let files_dir = plain_dir(&root.join("files"));
    for (index, &key) in ALLOWED_KEYS.iter().enumerate() {
        let Some((category, name)) = key.split_once('/') else {
            continue;
        };
        let dir = root.join(category);
        if !(if category == "files" {
            files_dir
        } else {
            icons_dir
        }) {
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
        pack.0[index] = Some(svg);
    }
    pack
}

fn read_cache(path: &Path) -> Option<Pack> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_CACHE_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .ok()?
        .take(MAX_CACHE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    parse_cache(&bytes)
}

fn parse_cache(bytes: &[u8]) -> Option<Pack> {
    if bytes.len() > MAX_CACHE_BYTES {
        return None;
    }
    let mut rest = bytes.strip_prefix(PACK_MAGIC)?;
    let (count, next) = rest.split_at_checked(2)?;
    let count = u16::from_le_bytes(count.try_into().ok()?) as usize;
    if count == 0 || count > ALLOWED_KEYS.len() {
        return None;
    }
    rest = next;
    let mut pack = Pack::new();
    let mut total = 0;
    for _ in 0..count {
        let (&key_len, next) = rest.split_first()?;
        let (length, next) = next.split_at_checked(4)?;
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        if key_len == 0
            || key_len > 80
            || length > MAX_SVG_BYTES as usize
            || total + length > MAX_PACK_BYTES
        {
            return None;
        }
        let (key, next) = next.split_at_checked(key_len as usize)?;
        let (svg, next) = next.split_at_checked(length)?;
        let key = std::str::from_utf8(key).ok()?;
        let svg = std::str::from_utf8(svg).ok()?;
        let index = key_index(key)?;
        if pack.0[index].is_some() || !valid_svg(svg, key.starts_with("files/")) {
            return None;
        }
        pack.0[index] = Some(svg.to_owned());
        total += length;
        rest = next;
    }
    rest.is_empty().then_some(pack)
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

fn svg_at(index: usize) -> Option<&'static str> {
    SELECTED
        .get()
        .and_then(|pack| pack.local.as_ref())
        .and_then(|pack| pack.0[index].as_deref())
        .or_else(|| imported_svg(ALLOWED_KEYS[index]))
}

/// A navigation glyph from the locally imported pack.
pub fn glyph(name: &str) -> Option<&'static [u8]> {
    match selected_artwork() {
        Artwork::Original => svg_at(glyph_index(name)?).map(str::as_bytes),
        Artwork::Paper => crate::paper::glyph(name).map(str::as_bytes),
        Artwork::Paper2 => crate::paper2::glyph(name).map(str::as_bytes),
    }
}

/// A file picture from the locally imported pack.
pub fn picture(name: &str) -> Option<&'static str> {
    match selected_artwork() {
        Artwork::Original => svg_at(picture_index(name)?),
        Artwork::Paper => crate::paper::picture(name),
        Artwork::Paper2 => crate::paper2::picture(name),
    }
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
    fn paper2_never_opens_the_private_pack() {
        for artwork in [Artwork::Paper, Artwork::Paper2] {
            let prepared = prepare(artwork);
            assert_eq!(prepared.artwork, artwork);
            assert!(prepared.local.is_none());
        }
        let fallback = PreparedPack::fallback();
        assert_eq!(fallback.artwork, Artwork::Paper2);
        assert!(fallback.local.is_none());
        assert_eq!(ALLOWED_KEYS.len(), 76);
    }

    #[test]
    fn missing_assets_fall_back() {
        assert!(glyph("not-an-icon").is_none());
        assert!(picture("../not-a-file").is_none());
    }

    #[test]
    fn generated_icon_indices_match_the_allowlist() {
        for (index, &key) in ALLOWED_KEYS.iter().enumerate() {
            assert_eq!(key_index(key), Some(index));
            let (category, name) = key.split_once('/').unwrap();
            if category == "icons" {
                assert_eq!(glyph_index(name), Some(index));
            } else {
                assert_eq!(picture_index(name), Some(index));
            }
        }
        for name in ["", "../secret", "☃", &"x".repeat(81)] {
            assert!(glyph(name).is_none());
            assert!(picture(name).is_none());
        }
        // Same basenames are distinct, and identical art bytes do not alias slots.
        assert_ne!(glyph_index("folder"), picture_index("folder"));
    }

    #[test]
    fn indexed_pack_keeps_namespaces_and_missing_slots_distinct() {
        let glyph_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0 L16 16"/></svg>"#;
        let picture_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><path d="M1 1 L48 48"/></svg>"#;
        let mut bytes = PACK_MAGIC.to_vec();
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        for (key, svg) in [("icons/folder", glyph_svg), ("files/folder", picture_svg)] {
            bytes.push(key.len() as u8);
            bytes.extend_from_slice(&(svg.len() as u32).to_le_bytes());
            bytes.extend_from_slice(key.as_bytes());
            bytes.extend_from_slice(svg.as_bytes());
        }
        let pack = parse_cache(&bytes).unwrap();
        assert_eq!(pack.len(), 2);
        assert_eq!(
            pack.0[glyph_index("folder").unwrap()].as_deref(),
            Some(glyph_svg)
        );
        assert_eq!(
            pack.0[picture_index("folder").unwrap()].as_deref(),
            Some(picture_svg)
        );
        assert!(pack.0[picture_index("unknown").unwrap()].is_none());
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
    fn runtime_cache_is_bounded_and_rejects_truncation_traversal_and_duplicates() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0 L16 16"/></svg>"#;
        let cache = |keys: &[&str]| {
            let mut bytes = PACK_MAGIC.to_vec();
            bytes.extend_from_slice(&(keys.len() as u16).to_le_bytes());
            for key in keys {
                bytes.push(key.len() as u8);
                bytes.extend_from_slice(&(svg.len() as u32).to_le_bytes());
                bytes.extend_from_slice(key.as_bytes());
                bytes.extend_from_slice(svg.as_bytes());
            }
            bytes
        };
        let valid = cache(&["icons/kf-home", "icons/kf-download"]);
        assert_eq!(parse_cache(&valid).unwrap().len(), 2);
        for end in 0..valid.len() {
            assert!(parse_cache(&valid[..end]).is_none());
        }
        assert!(parse_cache(&cache(&["icons/kf-home", "icons/kf-home"])).is_none());
        assert!(parse_cache(&cache(&["../secret"])).is_none());
        let mut trailing = valid;
        trailing.push(0);
        assert!(parse_cache(&trailing).is_none());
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
        assert_eq!(
            pack.0[key_index("icons/kf-home").unwrap()].as_deref(),
            Some(svg)
        );
        assert!(pack.0[key_index("icons/kf-download").unwrap()].is_none());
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
        for (key, svg) in ALLOWED_KEYS
            .iter()
            .zip(pack.0)
            .filter_map(|(key, svg)| svg.map(|svg| (key, svg)))
        {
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
