<p align="center"><img src="docs/aevra-mark.svg" width="96" alt="Aevra mark"></p>

<h1 align="center">Aevra</h1>
<p align="center">A quieter place for your files.</p>
<p align="center">Rust · GPUI · Windows-first · AGPL-3.0</p>

Aevra is an independent, Finder-inspired file manager in development, based on
[Arke](https://github.com/Koimsurai/Arke). It preserves the original native
file operations and rendering architecture while exploring a calm white and
silver interface, a translucent sidebar, and a coherent library of original
icons.

> Development source only. No Aevra installer or production-ready binary has
> been released. Application identity, updater, shell integration, and profile
> isolation still need verification before distributing or trying builds on a
> machine with Arke installed.

## Design

- White file pane, soft silver window chrome, graphite text, and a restrained
  blue selection color.
- Light as the initial appearance; dark themes and accent preferences remain.
- Existing Windows backdrop capability for the chrome, with a solid fallback.
- Preserve keyboard navigation, screen-reader semantics, file integrity,
  Quick Look, split panes, and native performance.

See [visual target](docs/aevra-preview.svg) (concept, not a native screenshot) and
[design direction and release gates](docs/aevra-design.md). Upstream
documentation and historical changelogs describe Arke, not verified Aevra releases.

## Origin and licensing

Aevra is a modified version of Arke, not an official Arke or Apple product.
Based on Arke main at `df7325482a0a7b7622438f57830c3d098547f047`.
Copyright (C) 2026 Koimsurai. Modified on 2027-01-01.

The source remains licensed under [AGPL-3.0-only](LICENSE). Original
[NOTICE](NOTICE), [trademark terms](TRADEMARK.md),
[third-party notices](THIRD_PARTY_NOTICES.md), and
[dependency licenses](THIRD_PARTY_LICENSES.md) are preserved.
