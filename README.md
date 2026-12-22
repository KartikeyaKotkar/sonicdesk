# SonicDesk

SonicDesk adds short mechanical sounds to six Hyprland interactions. It runs
locally as your user, does not log desktop activity and needs no elevated
input access. Focus feedback is off by default.

[Watch the live Hyprland recording](docs/demo.mp4). The same window and
workspace actions run twice in a nested Hyprland 0.57.2 session. The first
pass is muted. Around 12 seconds in, `sonicdesk toggle` enables feedback.
The recording captures the release daemon’s stereo output through a
dedicated PipeWire sink. Focus feedback is enabled and volume is set to 85%
for the demo.

The terminal panels are recording aids. They read live Hyprland events,
SonicDesk status, the session configuration and the bundled PCM files.
The actions are scripted through `hyprctl`. The windows, transitions and
sound all come from the running session.

## Build and run

Use Linux with Hyprland and SDL 3.2+ (libSDL3). Building
requires Rust 1.89+, Cargo, a linker and the SDL3 development library.
Cargo may need network access on the first build. The installed program
works offline. Python 3 is only needed for the smoke test and sample generator.
On KDE Plasma, the CLI can preview sounds but automatic feedback requires
a Hyprland session. There is no KWin event adapter yet.

```sh
cargo build --locked --release
install -Dm755 target/release/sonicdesk "$HOME/.local/bin/sonicdesk"
export PATH="$HOME/.local/bin:$PATH"
sonicdesk start
```

Keep the first terminal open. In a second terminal with the same PATH, run
the following commands. Start at low speaker volume.

```sh
sonicdesk doctor
sonicdesk status
sonicdesk test window_opened
sonicdesk volume 25
sonicdesk profile mechanical
sonicdesk mute
sonicdesk toggle
sonicdesk reload
sonicdesk stop
```

`start` runs in the foreground. Ctrl+C and SIGTERM also stop it. Only one
daemon can run per private `XDG_RUNTIME_DIR`. The doctor checks configuration,
assets, compositor and audio independently of daemon startup. A missing
daemon alone does not fail the check.

## Automatic startup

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

## Settings

Defaults are embedded. To customize them, copy [default.toml](config/default.toml)
to `$XDG_CONFIG_HOME/sonicdesk/config.toml` (normally
`~/.config/sonicdesk/config.toml`) or create a partial file like this one.

```toml
[general]
volume = 0.18

[events.window_focused]
enabled = true
volume = 0.3
cooldown_ms = 200
```

Run `sonicdesk reload` after editing. Invalid settings leave the previous
configuration active. A successful reload or restart replaces temporary
CLI changes. Removing the file restores defaults on reload.

- General settings include `enabled`, `volume` (0–1) and `profile` (only
  `"mechanical"`). The CLI takes volume in whole percent from 0 to 100.
- Audio settings include `max_voices` (1–16, default 4), `pitch_variation`
  (0–0.25, default 0.04) and `spatial_audio` (boolean).
- Each event accepts `enabled`, `volume` (0–1) and `cooldown_ms` (0–60000).
  Preview with `sonicdesk test EVENT` even if the event is disabled.
  Mute, zero volume, cooldowns and voice limits still apply.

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

## Troubleshooting and tests

If status reports `hyprland=false`, check the session's
`HYPRLAND_INSTANCE_SIGNATURE` and `$XDG_RUNTIME_DIR/hypr`. If the named
socket is absent or stale, SonicDesk looks for exactly one live instance. If status
reports `audio=false`, check the default SDL playback device. The daemon
retries unavailable connections every two seconds. When connected, it
blocks waiting for events. SDL handles mixing and default device changes.
The daemon releases the playback device after one second without sounds.
An idle daemon can report `audio=true` because SDL is ready to reopen playback
on demand. Run `sonicdesk doctor` for a fresh device check. Serde and TOML
handle configuration in the daemon.

```sh
cargo test --locked
cargo build --locked --release
python3 tests/smoke.py
```

The Rust tests use dummy SDL audio, paired control sockets and mock input.
The smoke test needs permission to bind temporary Unix sockets. It starts a
private mock compositor, sends a burst of events, replaces the compositor
and checks shutdown. It does not use your desktop or speakers.

## Local validation

A release build ran on an AMD Ryzen 7 4800H under Hyprland 0.57.2 nested in
virtual KWin. All six IPC event types appeared during window and workspace
operations. SDL 3.4.22 used PipeWire 1.6.12 with a 48 kHz stereo virtual
sink and a requested 256-frame buffer.

| Workload | CPU, one core | Sampled RSS |
| --- | --- | --- |
| Idle, 10 seconds | 0 recorded ticks | 8,688 KiB |
| 12 workspace switches over 6.1 seconds | 0.66% | 10,140 KiB |
| Muted, 12 switches over 6.1 seconds | 0 recorded ticks | 8,704 KiB |

CPU figures use differences in Linux process user and system ticks. Zero
ticks means below measurement resolution. RSS was sampled at the end of
each interval. These are short local measurements.

A second IPC listener timestamped workspace events. A monitor of the virtual
sink reported the first signal above threshold in 5 ms blocks. Median delay
across 11 warm switches was 14.1 ms. The first switch after idle took 33.7 ms,
above the 30 ms target. This includes monitor buffering and excludes
physical playback. A separate 128-frame trial raised active CPU to about
0.99% and still took 30.3 ms after idle, so the default remains 256.
Validate cold starts with a synchronized hardware loopback, hotplug and
longer sessions before making end-to-end latency claims.

## Licensing

Source code uses the [MIT license](LICENSE). The original mechanical
[assets and provenance](assets/soundpacks/mechanical/README.md) are CC0.
