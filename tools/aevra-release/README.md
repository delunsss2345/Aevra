# Build Aevra Preview 13 for Windows

Public builds exclude the optional Big Sur icon kit. The exact application
source is [5ae5b806](https://github.com/delunsss2345/Aevra/tree/5ae5b806ce57a411f6c58a01833178ae4072ccb2).
Use the pinned Rust toolchain, native x64 Windows MSVC and SDK FXC. See the
[build workflow](../../.github/workflows/aevra-preview13.yml) and
[verified run](https://github.com/delunsss2345/Aevra/actions/runs/53106349388).

```powershell
$env:AEVRA_PORTABLE_PREVIEW = "1"
Remove-Item Env:AEVRA_ICON_PACK -ErrorAction SilentlyContinue
$env:ARKE_RELEASES_REPO = ""
$env:ARKE_VERSION = "0.1.0-preview.13"
$env:ARKE_COMMIT = "5ae5b806"
$env:CARGO_PROFILE_RELEASE_LTO = "thin"
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16"
# Locate x64 SDK fxc.exe as in the workflow.
cargo build --locked --release -p arke-app --bin arke
```

The executable is target/release/arke.exe (rename to Aevra.exe). Confirm 16
precompiled shader stages. For the installer, stage Aevra.exe, README.txt,
SHA256SUMS.txt and source/ containing the five license/notice documents,
Aevra.ico (crates/app/assets/brand/arke.ico), this directory's Aevra-Setup.nsi,
BUILD.txt, the exact CI aevra-preview13.yml, build.log, icon-tests.log,
startup.csv, startup-summary.txt and size.txt. Logs are from the verified CI
artifact; the benchmark uses a synthetic 76-entry cache, not personal artwork.
Run NSIS 3.11 makensis Aevra-Setup.nsi from source/.

The unsigned per-user setup chooses a new folder, never registers associations
automatically and restores owned defaults before uninstalling. If executable
removal fails, it aborts before removing recovery files. Installer CRC and
embedded EXE hash were verified; interactive wizard and uninstallation have not
been tested on physical Windows. Original AGPL-3.0-only and third-party licenses
and attribution are retained. This release's packaging-only changes do not
alter the benchmarked application code.
