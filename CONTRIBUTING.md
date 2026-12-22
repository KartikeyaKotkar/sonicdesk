# Building SonicDesk

Use Rust 1.89 or later with Cargo, a C compiler and SDL3. Build from the
repository root. The [desktop workflow](.github/workflows/build.yml)
pins SDL 3.4.22 downloads and checks SHA-256 before unpacking. Packages
use Python 3.11+ and land in `dist/` with a checksum beside each archive.

## Linux

Install SDL3 development headers, pkg-config, GTK 3 development headers
and a C compiler. GTK is optional if you build just the daemon with
`cargo build --locked --release`.

```sh
scripts/build-linux.sh
cargo test --locked
python3 tests/smoke.py
python3 scripts/package.py linux
```

The smoke test runs the release binary with dummy audio and a mock
Hyprland socket in a private temporary directory. It exercises a burst
of events, a rejected reload, a stale socket and clean shutdown.
It does not need access to your desktop.

To install both binaries and the desktop launcher for your user account,
run the following commands. Your session must include `~/.local/bin` in
its PATH for the launcher to work.

```sh
install -Dm755 target/release/sonicdesk "$HOME/.local/bin/sonicdesk"
install -Dm755 target/release/sonicdesk-settings "$HOME/.local/bin/sonicdesk-settings"
install -Dm644 packaging/sonicdesk.desktop "$HOME/.local/share/applications/sonicdesk.desktop"
```

## Windows

Install Visual Studio Build Tools with Desktop development with C++ and
the Rust MSVC toolchain. Extract the
[SDL3 VC development archive](https://github.com/libsdl-org/SDL/releases/tag/release-3.4.22)
into the directory below. Run in PowerShell.

```powershell
$env:SDL3_DIR = "$env:TEMP\SDL3-3.4.22\lib\x64"
$env:PATH = "$env:SDL3_DIR;$env:PATH"
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo test --locked
python scripts/package.py windows
```

For MinGW, set `SDL3_DIR` to the distribution's
`x86_64-w64-mingw32/lib` directory, build the `x86_64-pc-windows-gnu`
target and pass `--windows-target x86_64-pc-windows-gnu` to the packager.
Keep the original SDL directory layout so it can locate the DLL and license.

## macOS

Install Xcode Command Line Tools. Mount the
[SDL3 disk image](https://github.com/libsdl-org/SDL/releases/tag/release-3.4.22).
The package script combines Intel and Apple silicon executables, embeds the
framework and applies a local ad hoc signature. It needs no developer identity.

```sh
export SDL3_DIR=/Volumes/SDL3/SDL3.xcframework/macos-arm64_x86_64
export MACOSX_DEPLOYMENT_TARGET=12.0
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --locked --release --target aarch64-apple-darwin --target x86_64-apple-darwin
DYLD_FRAMEWORK_PATH="$SDL3_DIR" cargo test --locked
python3 scripts/package.py macos
```

## Changes and review

- Keep a commit focused on one behavior. Describe what changed and why.
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`
  and the tests for the affected platforms.
- Check the packaged application. Try mute, preview, volume, invalid config
  reload, audio device changes, diagnostics and quit. Confirm that the
  diagnostics contain no window names, paths or individual activity.
- Measure fresh idle and post-playback memory separately. For latency,
  distinguish first playback after idle from warm playback.
- When changing bundled sound assets, update the generator and provenance.
  Run `python3 scripts/samples.py` to regenerate the mechanical samples.

Please follow the [community guidelines](CODE_OF_CONDUCT.md) in issues and reviews.
