# Build the Aevra Windows preview

Public binaries do not include the optional Big Sur design kit.

## Build

Use Rust stable 1.101.0 and the x86_64-pc-windows-gnu target, with the MinGW-w64
x64 POSIX C/C++ compiler, linker, resource tools and binutils installed. Set:

- AEVRA_PORTABLE_PREVIEW=1
- AEVRA_ICON_PACK must be unset
- ARKE_RELEASES_REPO must be empty (auto-updater disabled for this preview)
- ARKE_VERSION=0.1.0-preview.11
- ARKE_COMMIT=22612cd7-preview11
- CARGO_PROFILE_DEV_DEBUG=0

On a POSIX shell:

```sh
export AEVRA_PORTABLE_PREVIEW=1 ARKE_RELEASES_REPO="" ARKE_VERSION=0.1.0-preview.11 ARKE_COMMIT=22612cd7-preview11 CARGO_PROFILE_DEV_DEBUG=0
unset AEVRA_ICON_PACK
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
cargo +stable build --locked -p arke-app --bin arke --target x86_64-pc-windows-gnu
```

Target executable: target/x86_64-pc-windows-gnu/debug/arke.exe; rename to Aevra.exe.
The build log must say `Aevra local icon pack: 0 assets`.

## Installer

Use NSIS 3.11. The script in this directory documents the packaging and
uninstallation behavior. Create a staging directory with Aevra.exe, README.txt,
SHA256SUMS.txt and a source/ subdirectory. Copy this NSIS script into source/,
name it Aevra-Setup.nsi, and copy the project's Aevra brand icon
crates/app/assets/brand/arke.ico as source/Aevra.ico.

Copy LICENSE, NOTICE, THIRD_PARTY_LICENSES.md, THIRD_PARTY_NOTICES.md and
TRADEMARK.md into source/. Provide Aevra-Preview-Source.patch (the diff from
the design branch base 22612cd70fe6982bcf13654de6747c97de8875be),
BUILD.txt (these build instructions), DESIGN-REFERENCE.txt, SHADER-TEST.txt,
UI-TESTS.txt and INTEGRATION-TESTS.txt (corresponding verification notes).
Run `makensis Aevra-Setup.nsi` from source/. The resulting setup is an
unsigned experimental Windows x64 installer. It requests no elevation,
installs into a new directory and never registers folder associations on
installation. Uninstall calls `--aevra-restore-owned-folders` before deletion.

The source, including modified files, and all licenses remain under the
applicable AGPL-3.0-only and third-party terms. Upstream release/automation
workflows are omitted in this fork's release commit to avoid publishing
or running Arke-branded builds from the Aevra repository.
