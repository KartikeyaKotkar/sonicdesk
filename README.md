# SonicDesk

[![Desktop builds](https://github.com/KartikeyaKotkar/sonicdesk/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/KartikeyaKotkar/sonicdesk/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-247964)](LICENSE)

Hear a spring release when a window opens, a latch when it closes and
a soft slide when you switch workspaces. SonicDesk adds short mechanical
sounds to desktop interactions, with small variations in pitch and volume.
It runs offline and leaves focus sounds off by default.

**[Download the preview](https://github.com/KartikeyaKotkar/sonicdesk/releases)** · [Watch with sound](docs/demo.mp4) · [Build from source](CONTRIBUTING.md) · [Memory measurements](docs/performance.md)

[![Live Hyprland recording showing desktop events and the demo configuration](docs/preview.png)](docs/demo.mp4)

*25-second Hyprland recording. The same actions play twice. Sound starts
on the second pass. The terminal panels are recording aids.*
[How it was captured](#about-the-demo)

## Choose your desktop

| Platform | Controls | Automatic feedback |
| --- | --- | --- |
| Linux x86-64 | GTK 3 settings window and CLI | Six Hyprland events listed below |
| Windows 10/11 x64 | Notification area menu | Top-level window show, hide and foreground changes |
| macOS 12+ on Intel or Apple silicon | Menu bar | Regular app launch, quit, activation and Space changes |

Focus sounds are off by default. Windows show and hide can include actions
other than creation and destruction. macOS observes applications through
NSWorkspace, so opening a second window inside a running app may be silent.
No Accessibility permission is needed. Linux desktops other than Hyprland
can preview sounds but have no automatic feedback yet.

## Get started

Choose your platform from [Releases](https://github.com/KartikeyaKotkar/sonicdesk/releases)
or [build locally](CONTRIBUTING.md). Each archive includes setup notes, a
sample configuration and licenses. Windows builds are unsigned. Mac builds
use ad hoc signatures and have no Apple notarization. Your OS may block
these development builds. Only open software you trust.

- **Windows** — Extract the whole ZIP, keep `SDL3.dll` next to
  `SonicDesk.exe` and open the executable. Check hidden tray icons.
- **macOS** — Move `SonicDesk.app` to Applications, open it and use
  the speaker menu. The app has no Dock window.
- **Linux** — Install SDL 3.2+ and GTK 3. Extract the tarball, keep the two
  executables together and run `./sonicdesk gui`. Click **Start**.
  Closing the window leaves the daemon running and releases GTK.
  The headless CLI needs only SDL3.

Start at low speaker volume. Try **Preview**, adjust the volume, then open
and close a window or switch apps. Use **Quit** or **Stop** to end feedback.

## Report a problem

Before quitting, open **Diagnostics**. On Linux you can also run
`sonicdesk report`. Use **Copy report**, or Ctrl+C in the Windows
diagnostics dialog. Review the text before pasting it into
the [bug report form](https://github.com/KartikeyaKotkar/sonicdesk/issues/new?template=bug.yml).
Include the OS version, exact steps and expected behavior. Please omit private files, screenshots with personal
information and full system logs.

The report contains version, platform, audio and event source status, and
up to 16 recent health messages with relative times. The log lives in RAM.
No desktop activity history, window titles, paths or raw error messages
are included. SonicDesk never submits reports for you. A crash clears the
log. If the app fails to start, include the startup error after redaction.

For a new interaction or integration, [describe your use case](https://github.com/KartikeyaKotkar/sonicdesk/issues/new?template=feature.yml).
Please [report security issues privately](SECURITY.md).

## Settings

Changes made through the controls last for the current session. To save
preferences, copy [default.toml](config/default.toml) to the path below
or create a partial file, then choose **Reload** or **Reload settings**.

| Platform | Configuration |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/sonicdesk/config.toml` or `~/.config/sonicdesk/config.toml` |
| Windows | `%APPDATA%\SonicDesk\config.toml` |
| macOS | `~/Library/Application Support/SonicDesk/config.toml` |

```toml
[general]
volume = 0.18

[events.window_focused]
enabled = true
volume = 0.3
cooldown_ms = 200
```

Invalid reloads keep previous settings. Removing the file and reloading
restores defaults. The only bundled profile is `mechanical`.

- General and event volumes range from 0 to 1. Each event also accepts
  `enabled` and `cooldown_ms` (0–60000).
- Audio settings include `max_voices` (1–16, default 4), `pitch_variation`
  (0–0.25, default 0.04) and `spatial_audio` (boolean).

## Linux commands

```sh
sonicdesk gui
sonicdesk status
sonicdesk test window_opened
sonicdesk volume 25
sonicdesk mute
sonicdesk toggle
sonicdesk reload
sonicdesk doctor
sonicdesk report
sonicdesk stop
```

For headless use, run `sonicdesk start` in the foreground. Ctrl+C and
SIGTERM stop the daemon. Preview can play a disabled event but respects
mute, zero volume, cooldowns and voice limits.

If `hyprland=false`, check `HYPRLAND_INSTANCE_SIGNATURE` and
`$XDG_RUNTIME_DIR/hypr`. SonicDesk retries every two seconds and can
recover a single live instance after a stale socket. Audio starts in
`standby`, becomes `ready` after initialization and returns to standby
after 30 seconds of silence. If `unavailable`, run `sonicdesk doctor`
to check the device. Playback retries on the next audible event after a
two-second backoff. Doctor output may include paths. Use `report` for sharing.

### Hyprland events

| Event | Hyprland message | Sound |
| --- | --- | --- |
| window_opened | openwindow | Spring release |
| window_closed | closewindow | Latch |
| window_focused | activewindowv2 | Light tap |
| workspace_changed | workspacev2 | Sliding rail |
| fullscreen_changed | fullscreen | Higher on entry, lower on exit |
| window_moved | movewindowv2 | Sliding catch between workspaces |

Workspace changes pan slightly according to numeric workspace direction
when spatial audio is enabled. No window position lookup is required.
The daemon listens to the event socket only. It ignores legacy duplicates
and discards titles. It does not monitor input, files or the clipboard.

### Linux automatic startup

For sessions that activate the systemd graphical session target, install
the user unit after stopping any manually started instance.

```sh
install -Dm644 packaging/sonicdesk.service "$HOME/.config/systemd/user/sonicdesk.service"
systemctl --user daemon-reload
systemctl --user enable --now sonicdesk.service
```

Use `systemctl --user disable --now sonicdesk.service` to undo automatic startup.
For a Hyprland session without that target, configure the session's startup
command to run `~/.local/bin/sonicdesk start` once instead. Use only one
startup method.

## About the demo

The same window and workspace actions run twice in a nested Hyprland 0.57.2 session. The first
pass is muted. Around 12 seconds in, `sonicdesk toggle` enables feedback.
The recording captures the release daemon’s stereo output through a
dedicated PipeWire sink. Focus feedback is enabled and volume is set to 85%
for the demo.

The terminal panels are recording aids. They read live Hyprland events,
SonicDesk status, the session configuration and the bundled PCM files.
The actions are scripted through `hyprctl`. The windows, transitions and
sound all come from the running session.

## Licensing

Source code uses the [MIT license](LICENSE). Original mechanical
[sound assets](assets/soundpacks/mechanical/README.md) are CC0.
Windows and macOS packages include SDL3 under its zlib license.
