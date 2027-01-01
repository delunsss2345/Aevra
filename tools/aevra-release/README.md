# Build Aevra Preview 12 for Windows

Public builds exclude the optional Big Sur icon kit. The exact application
source is [aa56db9a](https://github.com/delunsss2345/Aevra/tree/aa56db9a0f2041b811b0e004be8a8698e8f3821c).
Use the pinned Rust toolchain, native x64 Windows MSVC and SDK FXC. See the
[build workflow](../../.github/workflows/aevra-preview12.yml) and
[verified run](https://github.com/delunsss2345/Aevra/actions/runs/53100506916).

```powershell
$env:AEVRA_PORTABLE_PREVIEW = "1"
Remove-Item Env:AEVRA_ICON_PACK -ErrorAction SilentlyContinue
$env:ARKE_RELEASES_REPO = ""
$env:ARKE_VERSION = "0.1.0-preview.12"
$env:ARKE_COMMIT = "aa56db9a"
$env:CARGO_PROFILE_RELEASE_LTO = "thin"
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16"
# Locate x64 SDK fxc.exe as in the workflow.
cargo build --locked --release -p arke-app --bin arke
```

The executable is target/release/arke.exe (rename to Aevra.exe). Confirm 16
precompiled shader stages. For the installer, stage Aevra.exe, README.txt,
SHA256SUMS.txt and source/ containing the five license/notice documents,
Aevra.ico (crates/app/assets/brand/arke.ico), this directory's Aevra-Setup.nsi,
BUILD.txt, Aevra-P11-Source.patch, Aevra-P12-Recycle.patch, the exact CI
aevra-preview12.yml, build.log, recycle-test.log, startup.csv,
startup-summary.txt and size.txt. The source patches supplement the full
corresponding source at the link above; logs are from the verified CI artifact.
Run NSIS 3.11 makensis Aevra-Setup.nsi from source/.

The unsigned per-user setup chooses a new folder, never registers associations
automatically and restores owned defaults before uninstalling. If executable
removal fails, it aborts before removing recovery files. Installer CRC and
embedded EXE hash were verified; interactive wizard and uninstallation have not
been tested on physical Windows. Original AGPL-3.0-only and third-party licenses
and attribution are retained. This release's packaging-only changes do not
alter the benchmarked application code.
