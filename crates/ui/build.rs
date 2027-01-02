// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.
//! Optional local icon overrides. The default build ships no third-party kit assets.
use std::{env, fs, path::PathBuf};

const GLYPHS: &[&str] = &[
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "refresh",
    "chevron-right",
    "plus",
    "close",
    "search",
    "copy",
    "rename",
    "trash",
    "more",
    "view-grid",
    "view-list",
    "view-columns",
    "view-photos",
    "sidebar",
    "tag",
    "volume-muted",
    "check",
    "settings",
    "clock",
    "history",
    "lock",
    "undo",
    "redo",
    "folder",
    "kf-download",
    "kf-documents",
    "kf-user",
    "file-ext",
    "feedback",
    "subfolders",
    "folder-plus",
    "restore",
    "density",
    "shelf",
    "play-badge",
    "tabs-side",
    "kf-desktop",
    "kf-pictures",
    "kf-music",
    "kf-videos",
    "win-min",
    "win-restore",
    "win-close",
    "menu",
    "theme",
    "external",
    "open",
    "open-with",
    "zip",
    "sun",
    "window",
    "copy-path",
    "font",
    "update",
    "tray",
    "tab-new",
    "tab-open",
    "workspaces",
    "explorer",
    "grip",
    "brush",
    "ft-archive",
    "preview",
    "window-start",
    "sort",
    "kf-home",
];
const FILES: &[&str] = &[
    "folder", "video", "unknown", "text", "photo", "numbers", "keynote",
];
const MAX_SVG_BYTES: u64 = 1024 * 1024;

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-env-changed=AEVRA_ICON_PACK");
    let out = PathBuf::from(
        env::var_os("OUT_DIR")
            .ok_or_else(|| std::io::Error::other("Cargo did not provide OUT_DIR"))?,
    );
    let mut generated =
        String::from("fn imported_svg(key: &str) -> Option<&'static str> { match key {\n");
    let mut imported_keys = Vec::new();
    if let Some(root) = env::var_os("AEVRA_ICON_PACK") {
        let root = PathBuf::from(root);
        for (category, names) in [("icons", GLYPHS), ("files", FILES)] {
            for name in names {
                let file = root.join(category).join(format!("{name}.svg"));
                println!("cargo:rerun-if-changed={}", file.display());
                let meta = match fs::metadata(&file) {
                    Ok(meta) => meta,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(err) => return Err(err),
                };
                if !meta.is_file() || meta.len() > MAX_SVG_BYTES {
                    return Err(std::io::Error::other("invalid local icon asset"));
                }
                let svg = fs::read_to_string(&file)?;
                if !svg.trim_start().starts_with("<svg") {
                    return Err(std::io::Error::other("expected a local SVG"));
                }
                let key = format!("{category}/{name}");
                generated.push_str(&format!("{key:?} => Some({svg:?}),\n"));
                imported_keys.push(key);
            }
        }
    }
    generated.push_str("_ => None,\n} }\n");
    // The runtime loader reads only the same names this build-time importer accepts.
    let allowed: Vec<String> = [("icons", GLYPHS), ("files", FILES)]
        .into_iter()
        .flat_map(|(category, names)| names.iter().map(move |name| format!("{category}/{name}")))
        .collect();
    generated.push_str(&format!("const ALLOWED_KEYS: &[&str] = &{allowed:?};\n"));
    // Map names straight to the immutable cache slots: no string construction or hashing
    // during painting. The full key list remains the on-disk format and validation oracle.
    for (function, names, offset) in [
        ("glyph_index", GLYPHS, 0),
        ("picture_index", FILES, GLYPHS.len()),
    ] {
        generated.push_str(&format!(
            "fn {function}(name: &str) -> Option<usize> {{ match name {{\n"
        ));
        for (index, name) in names.iter().enumerate() {
            generated.push_str(&format!("{name:?} => Some({}),\n", offset + index));
        }
        generated.push_str("_ => None,\n} }\n");
    }
    generated.push_str(&format!(
        "#[cfg(test)] const IMPORTED_KEYS: &[&str] = &{imported_keys:?};\n"
    ));
    println!(
        "cargo:warning=Aevra local icon pack: {} assets",
        imported_keys.len()
    );
    fs::write(out.join("aevra_icon_pack.rs"), generated)
}
