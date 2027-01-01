# Aevra design direction

A file manager should be quiet until the user needs a specific action.
First milestone: the white/silver Finder-inspired appearance, not a new file
engine. The source of inspiration is macOS Big Sur's organization of chrome,
paper, sidebar and toolbar. The LS Graphics kit is a visual reference only:
no third-party design files, typography assets or Apple icons are bundled
with the public source. A local opt-in import reads the icon pack supplied by
the user; these assets must not be committed or redistributed without the
necessary rights.

## Visual system

| Role | Light |
|---|---|
| File pane / overlay | `#FFFFFF` |
| Window chrome | `#EFF0F2` |
| Text | `#1B1B1B` |
| Selection and interaction | `#245DAE` |
| Folder | cool two-tone blue, low chroma |
| Line | ink at 10% |

Use native system fonts rather than distributing SF Pro. Keep the existing
theme token and density system so keyboard focus, scaling, high contrast,
locales, and user preferences are consistently handled.

## Milestones

1. Foundation (in progress): palette, white paper, original product mark,
   opt-in local import of the exact user-supplied cached glyphs and bitmap
   file icons, monochrome sidebar places, About page attribution and design
   documentation. No assistant-drawn navigation or file icons remain in the
   default assets; unprovided icons keep Arke's original artwork.
2. Identity isolation: independent app IDs, settings/cache and temporary
   directories, process IPC, shell registrations, Linux desktop IDs and
   package/installer names. Never reuse Arke's release signing key or updater.
3. Native chrome: compact sidebar with grouped favorites, toolbar with
   back/forward and view switcher, white content area, gentle translucent
   chrome with opaque fallback. Rework layouts with GPUI components, not CSS.
4. Native validation: test at 100/125/150% DPI, light/dark/high contrast,
   Windows 10 solid fallback and Windows 11 Mica/Acrylic; keyboard navigation,
   resize, selection, column/list/icon views, Quick Look, copy/undo and
   side-by-side coexistence with Arke. Record real screenshots.
5. Release only after independent app identity, licensing, verified builds,
   signing/update policy and above validation are complete.

No upstream PR, installer, automatic system takeover, or claimed performance
improvement is part of this first visual milestone.
