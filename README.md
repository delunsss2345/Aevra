<p align="center"><img src="docs/aevra-mark.svg" width="96" alt="Aevra mark"></p>

<h1 align="center">Aevra</h1>
<p align="center">A quieter place for your files.</p>
<p align="center">Rust · GPUI · Windows-first · AGPL-3.0</p>

<p align="center"><b>English</b> · <a href="docs/readme/README.zh-CN.md">简体中文</a> · <a href="docs/readme/README.zh-TW.md">繁體中文</a> · <a href="docs/readme/README.ja.md">日本語</a> · <a href="docs/readme/README.de.md">Deutsch</a> · <a href="docs/readme/README.es.md">Español</a> · <a href="docs/readme/README.pt-BR.md">Português (Brasil)</a> · <a href="docs/readme/README.ru.md">Русский</a> · <a href="docs/readme/README.fr.md">Français</a> · <a href="docs/readme/README.ko.md">한국어</a> · <a href="docs/readme/README.vi.md">Tiếng Việt</a></p>

<p align="center"><a href="https://aevra.me/">Website</a> · <a href="https://github.com/delunsss2345/Aevra/releases">Download</a> · <a href=".github/CONTRIBUTING.md">Contributing</a> · <a href="docs/README.md">Documentation</a> · <a href="docs/changelog/CHANGELOG.md">Changelog</a></p>

The localized overviews link to preserved Arke reference material where available. The English README is the source for current Aevra details.

Aevra is an independent, Finder-inspired file manager in development, based on
[Arke](https://github.com/Koimsurai/Arke). It preserves the original native
file operations and rendering architecture while exploring a calm white and
silver interface, a translucent sidebar, and a coherent library of original
icons.

> **Windows preview** (experimental, x64). Download the installer from
> [GitHub Releases](https://github.com/delunsss2345/Aevra/releases) or the
[Aevra website](https://delunsss2345.github.io/Aevra/).
> It is independently branded and has no automatic shell takeover or updater.
> The optional per-user folder integration is not yet validated on a real Windows
> test machine; the original Explorer choices can be restored from Settings.

### Preview 18 download size

- Windows x64 Setup: approximately 19.4 MiB (20.3 MB), compressed.
- Installed `Aevra.exe`: approximately 69.1 MiB (72.5 MB), excluding optional icon packs and cached data.

[Preview 18 release](https://github.com/delunsss2345/Aevra/releases/tag/v0.1.0-preview.18)

## What's different in Aevra?

Aevra builds on Arke's existing file operations, native rendering, and preview
architecture. The fork focuses on day-to-day usability and a lightweight Windows
experience.

- Finder-inspired white and silver layout, compact toolbar and sidebar, and
  adjustable translucent glass with a solid fallback.
- Three switchable [icon sets](#icon-artwork-sets): **Aevra**, **Paper**, and
  **Paper 2** (the default). Personal artwork can be loaded locally.
- Native Quick Look for images and PDFs, with bounded page and thumbnail caches.
- Preview 18: double-click `.docx`, `.xlsx`, and `.pptx`
  for read-only Office previews, with the existing external Open action retained.
  Search options are also more compact.
- Optional, reversible per-user folder integration. Win+E, explicit Explorer
  commands, and third-party Open/Save dialogs are not replaced.
- Windows x64 builds prioritize startup time and memory; see the measured CI
  comparisons below. Preview builds do not keep running in the background by default.

### Cloud Drives (experimental)

Read-only OneDrive and Google My Drive connections are being tested on separate
development branches, with on-demand file previews instead of entire-drive sync.
Uploaded DOCX preview has passed a mocked API-to-parser regression test; live
account sign-in and full Windows resource usage are not yet verified. Cloud
Drives is not part of the current public release.

## Screenshots

<p align="center"><img src="docs/screenshots/office-quick-look.webp" width="100%" alt="Read-only Word document Quick Look in Aevra"></p>

*Office Quick Look. Actual document preview cropped to remove surrounding personal folders.*

<p align="center"><img src="docs/screenshots/alternate-icons.webp" width="100%" alt="Aevra detailed file list with alternate folder and file icons; filenames, dates and sizes anonymized"></p>

*Alternative icon artwork shown in a privacy-edited screenshot. Labels are illustrative; dates and sizes are hidden. See more in the [website gallery](https://aevra.me/#screenshots).*

<p align="center"><img src="docs/screenshots/glass-list.webp" width="100%" alt="Aevra translucent file list with sample folders"></p>

*Translucent file list. The user screenshot has been edited to replace personal names, folder contents and storage details with illustrative sample data. Icon appearance may vary with the optional personal pack.*

<p align="center"><img src="docs/screenshots/appearance.webp" width="85%" alt="Aevra appearance settings for acrylic and file-pane translucency"></p>

*Appearance settings: Acrylic, glass style and independent file-pane tint.*

### Preview 12 performance

Native Windows x64 release build (MSVC, thin LTO, 16 precompiled shaders).
Same Windows CI runner, five fresh-process runs per version after warm-up,
1,000-file directory:

| Metric | Preview 11 | Preview 12 |
| --- | ---: | ---: |
| First frame | 464 ms | 150 ms |
| Full listing | 506 ms | 170 ms |
| Executable | 176 MiB | 69 MiB |

[Verified build and benchmark](https://github.com/delunsss2345/Aevra/actions/runs/53100506916).
Recycle confirmation flag regression passed; native dialog/installer behavior on
user hardware still needs testing. Results vary by PC.

### Preview 13 performance

Windows CI, same runner, five alternating fresh-process measurements after warm-up,
1,000-file directory. Preview 13 uses the optimized native executable.

| Metric | Preview 12 | Preview 13 (fallback) | Preview 13 (synthetic cache) |
| --- | ---: | ---: | ---: |
| First frame | 144 ms | 156 ms | 147 ms |
| Full listing | 161 ms | 174 ms | 166 ms |
| Executable | 69.1 MiB | 68.9 MiB | 68.9 MiB |

Four loader regression tests passed. The 76-entry synthetic cache is not
personal artwork. [Native build and benchmark](https://github.com/delunsss2345/Aevra/actions/runs/53106349388).
Public installer: 26.3 MiB. Native UI on user hardware is not yet independently tested.

## Design

- White file pane, soft silver window chrome, graphite text, and a restrained
  blue selection color.
- Light as the initial appearance; dark themes and accent preferences remain.
- Existing Windows backdrop capability for the chrome, with a solid fallback.
- Preserve keyboard navigation, screen-reader semantics, file integrity,
  Quick Look, split panes, and native performance.

See [design direction and release gates](docs/aevra-design.md). Upstream
documentation and historical changelogs describe Arke, not verified Aevra releases.

## Origin and licensing

Aevra is a modified version of Arke, not an official Arke or Apple product.
Based on Arke main at `df7325482a0a7b7622438f57830c3d098547f047`.
Copyright (C) 2026 Koimsurai. Modified on 2027-01-01.

The source remains licensed under [AGPL-3.0-only](LICENSE). Original
[NOTICE](NOTICE), [trademark terms](docs/legal/TRADEMARK.md),
[third-party notices](docs/legal/THIRD_PARTY_NOTICES.md), and
[dependency licenses](docs/legal/THIRD_PARTY_LICENSES.md) are preserved.

## Icon artwork sets

Open Settings → Appearance → **Icon set** and choose **Aevra**, **Paper**, or
**Paper 2**; restart Aevra to apply the choice. Paper 2 (195 SVGs) is the
default for a fresh installation. Paper includes the original 39 SVGs and
uses built-in artwork for types it doesn't cover. Aevra uses the original
built-in artwork, optionally overridden by your personal pack. Existing
explicit Paper 2/Aevra choices are preserved when upgrading.

### Optional personal icon pack

Choose the **Aevra** icon set to load a valid personal pack named
`aevra-icons` beside `Aevra.exe` at startup. The Paper sets never load that
private directory. No rebuild, account, upload or network access is needed.
The icon set works independently of the light/glass theme.

If you have your own licensed copy of the LS Graphics Big Sur kit, the optional
source importer extracts its existing artwork to the required directory layout:

```powershell
py -m pip install pymupdf pillow
py tools/import_big_sur_icons.py "MacOS-11-Big-Sur.zip" "C:\path\to\Aevra\aevra-icons"
```

Select **Aevra** under Appearance → Icon set and restart. Choose **Aevra**
rather than **Windows** under Appearance → File icons to use the personal
folder/file artwork. The separate File icons choice continues to select the
operating system's icons when set to Windows. Explicitly chosen favorite
icons remain yours. Device/status glyphs and unsupported kit entries retain
their original fallback instead of mislabeling a function. To restore all
fallback icons, close Aevra and rename or remove the personal directory.
The program loads only bounded, known static SVG names and rejects invalid or
external references. Your kit and any exported assets stay on your computer;
they are not part of the executable or public release and should not be
redistributed. The kit publisher and relevant rights holders' terms apply.

Developers may still opt in using the existing build-time AEVRA_ICON_PACK
variable, but public releases must leave it unset.
