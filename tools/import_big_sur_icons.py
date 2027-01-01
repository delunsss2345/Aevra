#!/usr/bin/env python3
"""Opt-in, local import of a user's own LS Graphics Big Sur Sketch kit.

No design assets are distributed with this script. It copies original bitmap data
and uses the outlines already present in Sketch's cached text-preview PDF.
"""
from __future__ import annotations

import argparse
import base64
import io
import json
import pathlib
import shutil
import tempfile
import xml.etree.ElementTree as ET
import zipfile

import fitz
from PIL import Image

NS = "http://www.w3.org/2000/svg"
XLINK = "http://www.w3.org/1999/xlink"
ET.register_namespace("", NS)
ET.register_namespace("xlink", XLINK)
ET.register_namespace("inkscape", "http://www.inkscape.org/namespaces/inkscape")

# Semantic matches only. The supplied kit includes just 67 distinct glyphs;
# reuse suitable glyphs for related actions, retain original status/device glyphs
# where the kit lacks an equivalent.
GLYPHS = {
    "arrow-left": 0x100189, "arrow-right": 0x10018A,
    "arrow-up": 0x100187, "refresh": 0x100148,
    "chevron-right": 0x10018A, "plus": 0x10017C,
    "close": 0x100184, "search": 0x1002AB,
    "copy": 0x100241, "rename": 0x10020E, "trash": 0x100211,
    "more": 0x100361, "view-grid": 0x1001F7,
    "view-list": 0x1002F2, "view-columns": 0x1003DF,
    "view-photos": 0x1003E1, "sidebar": 0x1003DA,
    "tag": 0x1002E1, "volume-muted": 0x1002A3,
    "check": 0x100185, "settings": 0x100306,
    "clock": 0x10042B, "history": 0x10042B,
    "lock": 0x1003A1, "undo": 0x10024C, "redo": 0x100250,
    "folder": 0x100215, "kf-download": 0x100078,
    "kf-documents": 0x100237, "kf-user": 0x10026D,
    "file-ext": 0x100237, "feedback": 0x100355,
    # The additional matching symbols, copied from the same cached previews.
    "subfolders": 0x100215, "folder-plus": 0x10017C,
    "restore": 0x10024C, "density": 0x1002F2, "shelf": 0x100223,
    "play-badge": 0x100284, "tabs-side": 0x1003DA,
    # The kit has no desktop, pictures, music or videos sidebar glyph. Use its
    # folder glyph for these real folders rather than invent another icon.
    "kf-desktop": 0x100215, "kf-pictures": 0x100215,
    "kf-music": 0x100215, "kf-videos": 0x100215,
    "win-min": 0x10017D, "win-restore": 0x100405,
    "win-close": 0x100184, "menu": 0x100361, "theme": 0x1001AE,
    "external": 0x100202, "open": 0x100075, "open-with": 0x100095,
    "zip": 0x10022D, "sun": 0x1001AE, "window": 0x1003DE,
    "copy-path": 0x100241, "font": 0x100095, "update": 0x100148,
    "tray": 0x100223, "tab-new": 0x10017C,
    "tab-open": 0x100215, "workspaces": 0x100405,
    # A home/explorer location uses the kit's folder glyph; the kit has no house.
    "kf-home": 0x100215, "explorer": 0x100215,
    "sort": 0x100300,
    "grip": 0x1007BE, "brush": 0x100265, "ft-archive": 0x10022D,
    "preview": 0x1003E1, "window-start": 0x1003DE,
}
FILES = {
    "Folder": "folder", "Video": "video", "Unknown": "unknown",
    "Text": "text", "Image": "photo", "Numbers": "numbers", "Keynote": "keynote",
}

def glyph_svg(pdf: fitz.Document, page_number: int) -> bytes:
    page = pdf[page_number]
    # Determine the existing glyph's actual visible bounds, not the surrounding
    # Sketch text-box size. The geometry itself is copied verbatim from the PDF.
    pix = page.get_pixmap(matrix=fitz.Matrix(12, 12), alpha=True)
    rgba = Image.frombytes("RGBA", (pix.width, pix.height), pix.samples)
    bbox = rgba.getchannel("A").getbbox()
    if not bbox:
        raise ValueError(f"empty glyph at PDF page {page_number}")
    x0, y0, x1, y1 = (v / 12 for v in bbox)
    width, height = x1 - x0, y1 - y0
    scale = 13.0 / max(width, height)
    dx = (16 - width * scale) / 2 - x0 * scale
    dy = (16 - height * scale) / 2 - y0 * scale
    original = ET.fromstring(page.get_svg_image(text_as_path=True))
    allowed = {"svg", "defs", "clipPath", "path", "g", "use"}
    for node in original.iter():
        if node.tag.rsplit("}", 1)[-1] not in allowed:
            raise ValueError(f"unexpected SVG element {node.tag}")
        if node.tag == f"{{{NS}}}use":
            href = node.get(f"{{{XLINK}}}href", "")
            if not href.startswith("#"):
                raise ValueError("external glyph reference")
            node.set("fill", "#000000")
    result = ET.Element(f"{{{NS}}}svg", {"width": "16", "height": "16", "viewBox": "0 0 16 16"})
    group = ET.SubElement(result, f"{{{NS}}}g", {
        "transform": f"translate({dx:.8f} {dy:.8f}) scale({scale:.8f})"
    })
    group.extend(list(original))
    return ET.tostring(result, encoding="utf-8", xml_declaration=False)

def bitmap_svg(data: bytes) -> bytes:
    with Image.open(io.BytesIO(data)) as im:
        if im.format != "PNG":
            raise ValueError("expected PNG")
        width, height = im.size
        if width <= 0 or height <= 0 or width > 1024 or height > 1024:
            raise ValueError("file icon dimensions out of bounds")
        im.verify()
    factor = 48 / max(width, height)
    w, h = width * factor, height * factor
    encoded = base64.b64encode(data).decode("ascii")
    svg = (f'<svg xmlns="{NS}" xmlns:xlink="{XLINK}" width="48" height="48" viewBox="0 0 48 48">'
           f'<image x="{(48-w)/2:.6f}" y="{(48-h)/2:.6f}" width="{w:.6f}" height="{h:.6f}" '
           f'xlink:href="data:image/png;base64,{encoded}"/></svg>')
    return svg.encode("ascii")

def run(source: pathlib.Path, out: pathlib.Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    manifest = {"source": "LS Graphics Big Sur UI Kit (user-provided)", "glyphs": {}, "files": {}}
    with tempfile.TemporaryDirectory() as temp:
        # Both the outer .zip and a raw Sketch document are supported.
        sketch_path = source
        if source.suffix.lower() == ".zip":
            with zipfile.ZipFile(source) as outer:
                items = [p for p in outer.infolist() if p.filename.endswith(".sketch")
                         and not p.filename.startswith("__MACOSX/")]
                if len(items) != 1 or items[0].file_size > 512 * 1024 * 1024:
                    raise ValueError("expected one bounded Sketch document")
                sketch_path = pathlib.Path(temp) / "kit.sketch"
                with outer.open(items[0]) as src, sketch_path.open("wb") as dst:
                    shutil.copyfileobj(src, dst)
        with zipfile.ZipFile(sketch_path) as sketch:
            meta = json.loads(sketch.read("text-previews/text-previews-metadata.json"))
            pdf = fitz.open(stream=sketch.read("text-previews/text-previews.pdf"), filetype="pdf")
            glyph_pages: dict[int, list[int]] = {}
            for key, value in meta.items():
                if not key.isdigit():
                    continue
                txt = value.get("string", {}).get("string", "").strip()
                if len(txt) == 1:
                    glyph_pages.setdefault(ord(txt), []).append(int(key))
            for name, code in GLYPHS.items():
                pages = glyph_pages.get(code, [])
                if not pages:
                    raise ValueError(f"missing supplied glyph {code:x} for {name}")
                page = max(pages, key=lambda n: pdf[n].rect.width * pdf[n].rect.height)
                dst = out / "icons" / f"{name}.svg"
                dst.parent.mkdir(exist_ok=True)
                dst.write_bytes(glyph_svg(pdf, page))
                manifest["glyphs"][name] = {"codepoint": f"U+{code:X}", "pdf_page": page}
            found = set()
            for path in sketch.namelist():
                if not path.startswith("pages/") or not path.endswith(".json"):
                    continue
                doc = json.loads(sketch.read(path))
                for layer in doc.get("layers", []):
                    name = layer.get("name", "")
                    family = name.removeprefix("#03 Tools/#01 Files/")
                    if family not in FILES or not name.startswith("#03 Tools/#01 Files/"):
                        continue
                    for child in layer.get("layers", []):
                        ref = child.get("image", {}).get("_ref")
                        if not ref or not ref.startswith("images/"):
                            continue
                        dest_name = FILES[family]
                        if dest_name in found:
                            raise ValueError(f"duplicate source file icon: {family}")
                        dst = out / "files" / f"{dest_name}.svg"
                        dst.parent.mkdir(exist_ok=True)
                        dst.write_bytes(bitmap_svg(sketch.read(ref)))
                        found.add(dest_name)
                        manifest["files"][dest_name] = {"source_symbol": name, "image": ref}
            if found != set(FILES.values()):
                raise ValueError("file icon inventory did not match expected symbols")
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    # Local-only compact cache: one disk read instead of one per glyph at app startup.
    entries = [(f"icons/{name}", out / "icons" / f"{name}.svg") for name in manifest["glyphs"]]
    entries += [(f"files/{name}", out / "files" / f"{name}.svg") for name in manifest["files"]]
    cache = bytearray(b"AEVRAICON1\0")
    cache += len(entries).to_bytes(2, "little")
    for key, path in sorted(entries):
        name = key.encode("ascii")
        svg = path.read_bytes()
        if len(name) > 80 or len(svg) > 1024 * 1024:
            raise ValueError(f"oversized local icon: {key}")
        cache += len(name).to_bytes(1, "little") + len(svg).to_bytes(4, "little") + name + svg
    if len(cache) > 8 * 1024 * 1024:
        raise ValueError("local icon cache exceeds 8 MiB")
    temp = out / "pack.bin.tmp"
    temp.write_bytes(cache)
    temp.replace(out / "pack.bin")
    print(f"Imported {len(manifest['glyphs'])} cached glyphs and {len(found)} original file images.")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=pathlib.Path)
    parser.add_argument("output", type=pathlib.Path)
    args = parser.parse_args()
    run(args.kit, args.output)
