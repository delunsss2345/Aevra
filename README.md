<p align="center"><img src="docs/aevra-mark.svg" width="96" alt="Aevra mark"></p>

<h1 align="center">Aevra</h1>
<p align="center">A quieter place for your files.</p>
<p align="center">Rust · GPUI · Windows-first · AGPL-3.0</p>

Aevra is an independent, Finder-inspired file manager in development, based on
[Arke](https://github.com/Koimsurai/Arke). It preserves the original native
file operations and rendering architecture while exploring a calm white and
silver interface, a translucent sidebar, and a coherent library of original
icons.

> **Windows preview** (experimental, x64). Download the installer from
> [GitHub Releases](https://github.com/delunsss2345/Aevra/releases).
> It is independently branded and has no automatic shell takeover or updater.
> The optional per-user folder integration is not yet validated on a real Windows
> test machine; the original Explorer choices can be restored from Settings.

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

### What's included

- A 1200×660 logical-pixel default window and adjustable light glass.
- Minimal toolbar and sidebar, with the full controls available in Settings.
- Native Windows 11 frame/corner preferences; the system controls the shadow.
- Optional per-user folder/drive default with a reversible journal. Win+E,
  explicit Explorer commands and third-party Open/Save dialogs are not replaced.
- The public build uses the existing source-licensed icon fallback; no Big Sur
  UI kit files or extracted assets are distributed.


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
[NOTICE](NOTICE), [trademark terms](TRADEMARK.md),
[third-party notices](THIRD_PARTY_NOTICES.md), and
[dependency licenses](THIRD_PARTY_LICENSES.md) are preserved.

## Optional personal icon pack

The default source tree uses Arke's original icon artwork. To privately try
the user-supplied Big Sur kit, extract the original cached glyph paths and file
images from your own copy of the Sketch document:

```powershell
py -m pip install pymupdf pillow
py tools/import_big_sur_icons.py "MacOS-11-Big-Sur.zip" aevra-local-icons
$env:AEVRA_ICON_PACK = (Resolve-Path aevra-local-icons).Path
```

Opt in before compiling. This is a local development configuration, not an
asset distribution; the kit is not bundled with this repository. The kit's
publisher and any underlying rights holders' terms apply. Missing artwork
uses existing Arke icons. The separate Aevra app mark is retained to avoid
confusion with the original Arke or Apple Finder.
