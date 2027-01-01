# Aevra developer preview (Windows x64)

The preview is opt-in, built from the independent Aevra source with
`AEVRA_PORTABLE_PREVIEW=1`. It is not an installer or a replacement for Windows
Explorer. It uses `aevra-data` next to its executable, a distinct IPC namespace,
AppUserModelID, credential target prefix and metadata stream. Shell takeover,
installer/uninstaller, index-service CLI and upstream updater are disabled in
this build. Source and public release packaging remain separate.

The user-provided Big Sur assets are supplied separately for personal local use
via `AEVRA_ICON_PACK`; they are not checked into this repository or published as
a GitHub release. Preserve all original license notices. Windows UI behavior
still requires a native test; cross-compilation alone cannot establish Mica,
DPI, shell or GPU behavior.
