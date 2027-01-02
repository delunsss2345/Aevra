# Aevra on Linux

Aevra comes from Arke (AGPL-3.0-only). Copyright and upstream license/notice files are included
with every package. The distributions' native packages and the per-user bundle use separate
paths so they can coexist with Arke; installing one never changes the default file manager.

## Build and package

On the target architecture, build the unchanged Rust crate and companion video host:

```sh
cargo build --locked --release -p arke-app -p arke-video-host
ARKE_REQUIRE_PACKAGES=1 packaging/linux/bundle.sh <version> "$(uname -m)" target/release/arke dist
```

Install nFPM first (without it only the tarball is made). `cargo xtask build` also invokes
the packaging script and writes SHA-256 companions. Build dependencies are in
`build-deps.sh`; actual desktop compatibility must be tested on the target Linux distribution.
Quick Look's video host needs GStreamer; its absence does not stop the main application.

| Artifact format | Install |
| --- | --- |
| `aevra-<version>-linux-<arch>.tar.gz` | `AEVRA_BUNDLE_PATH=/path/to/bundle.tar.gz sh packaging/linux/install.sh` (current user only) |
| `aevra-<version>-linux-<arch>.deb` | `sudo apt install ./aevra-….deb` |
| `aevra-<version>-linux-<arch>.rpm` | `sudo dnf install ./aevra-….rpm` or `sudo zypper install ./aevra-….rpm` |
| `aevra-<version>-linux-<arch>.pkg.tar.zst` | `sudo pacman -U ./aevra-….pkg.tar.zst` |

Packages install the program as `/usr/bin/aevra`, the separately named companion
`/usr/bin/aevra-video-host`, their AppStream metadata and desktop entry
`io.github.delunsss2345.Aevra.desktop` and matching icons. The tarball instead uses
`~/.local/aevra.app` and links `~/.local/bin/aevra`; uninstall it with
`sh packaging/linux/install.sh --uninstall`. Settings and caches use Aevra's XDG directories.
The optional privileged operations policy uses Aevra's own action and only the system package's
`/usr/bin/aevra`, never a user's writable installation. No privileged service is installed or
enabled by the package. The packages' optional search service uses the separate
`aevra-indexd` namespace if a user explicitly installs it.

## Distribution and updates

Use [Aevra's GitHub releases](https://github.com/delunsss2345/Aevra/releases) when Linux
artifacts are published. Aevra does not currently provide an official signed APT/RPM/pacman
repository; `install.sh --package` refuses rather than adding Arke's repository or signing key.
For native packages, install new verified packages using your distribution's manager.
The marker `/usr/share/aevra/packaged-by` prevents Aevra from replacing a package-owned binary.
The tarball installer checks the published SHA-256 before extracting a download; verify the
release's signature if one is available. No Linux release or compatibility claim is made here.
