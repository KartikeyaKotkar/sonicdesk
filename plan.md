# SonicDesk

> A physical-sounding desktop.

## 1. Overview

SonicDesk is a lightweight, offline desktop application that adds subtle, physically inspired audio feedback to everyday desktop interactions.

Windows, files, menus, scrolling and workspaces should feel like tangible objects rather than silent digital abstractions.

The goal is not to make computers noisier. It is to make them feel more tactile, responsive and satisfying.

## 2. Core Principles

- Local-first and fully offline.
- Free and open source.
- Minimal CPU and memory consumption.
- No telemetry, accounts or cloud services.
- Subtle sounds rather than distracting effects.
- Consistent acoustic identity across interactions.
- Configurable without unnecessary complexity.
- Linux-first development.

## 3. Unique Selling Point

Most desktop sound applications associate prerecorded sounds with individual events.

SonicDesk aims to introduce a material-based acoustic system where sounds respond to the nature of an interaction.

A window can sound like a lightweight wooden object. A file can sound like a sheet of paper. A workspace transition can sound like a mechanical sliding mechanism.

The long-term differentiator is contextual, parameterized audio rather than a conventional desktop soundboard.

## 4. Interaction Design

| Interaction | Acoustic feedback |
|---|---|
| Window opens | Soft mechanical release |
| Window closes | Gentle physical latch |
| Window minimizes | Descending mechanical movement |
| Window maximizes | Expanding mechanical click |
| Window snaps | Magnetic locking sound |
| Window focuses | Subtle tactile tap |
| Workspace changes | Sliding mechanism |
| File moves | Paper or material movement |
| File deletes | Soft crumpling sound |
| Scrolling | Velocity-sensitive texture |
| Dragging | Subtle surface friction |
| Menu opens | Small mechanical release |
| Menu closes | Soft contact sound |

Not every interaction should produce sound by default. Users must be able to disable individual events.

## 5. Material Sound Profiles

### Mechanical

- Precision switches
- Magnetic locks
- Metal mechanisms
- Muted mechanical impacts

### Wooden

- Soft wooden knocks
- Sliding surfaces
- Warm resonances
- Natural contact sounds

### Paper

- Page movements
- Light friction
- Folding textures
- Soft impacts

### Glass

- Delicate taps
- Smooth transitions
- Light resonances

### Minimal

- Extremely subtle synthetic sounds
- Short durations
- Low listening fatigue

The MVP will ship with one polished material profile.

## 6. Signature Features

### Contextual Sound

Different interactions produce variations of a shared acoustic vocabulary rather than repeatedly playing identical samples.

### Acoustic Weight

Where event data is available, the apparent weight of an interaction influences its sound.

Possible parameters:

- Window dimensions
- Movement velocity
- Interaction duration
- Event intensity
- Selected material

### Sound Variation

Small variations prevent repetitive listening fatigue.

- Pitch variation
- Volume variation
- Sample selection
- Resonance variation

### Spatial Audio

Optional stereo positioning based on an object's horizontal screen position.

### Acoustic Restraint

An intelligent event limiter prevents overlapping sounds, rapid repetition and excessive noise.

## 7. Technical Architecture

```text
Desktop / Compositor
        |
        v
Platform Event Adapter
        |
        v
Normalized Event Bus
        |
        v
Event Filtering
        |
        v
Acoustic Mapping Engine
        |
        v
Audio Mixer
        |
        v
System Audio Output
```

### Recommended Stack

- Language: Rust
- Audio playback: CPAL
- Audio decoding: Hound or Symphonia
- Configuration: Serde + TOML
- IPC: Unix domain sockets
- Logging: tracing
- Service management: systemd user service
- Initial interface: CLI

Avoid Electron, embedded browsers and heavyweight GUI frameworks.

## 8. Desktop Integration

### Phase 1: Hyprland

Use the compositor IPC event socket to detect supported window and workspace events.

Initial events:

- Window opened
- Window closed
- Active window changed
- Workspace changed
- Fullscreen state changed
- Window moved between workspaces

### Phase 2: Sway / i3

Implement an adapter using the compositor or window manager IPC interface.

### Phase 3: KDE Plasma

Investigate KWin scripting and supported desktop interfaces.

### Phase 4: GNOME

Investigate a GNOME Shell extension acting as an event bridge.

### Platform Limitations

Wayland does not provide unrestricted global access to all desktop interactions.

File operations, application menus, scrolling and drag events may require application-specific integrations or compositor support.

SonicDesk must not depend on privileged input monitoring or weakened desktop security.

## 9. Normalized Event Model

```rust
enum DesktopEvent {
    WindowOpened,
    WindowClosed,
    WindowFocused,
    WindowMinimized,
    WindowMaximized,
    WindowSnapped,
    WorkspaceChanged,
    WindowMoved,
    FileMoved,
    FileDeleted,
}
```

Each event may optionally include:

- Timestamp
- Window geometry
- Screen position
- Movement intensity
- Source adapter

Only collect metadata required for sound generation.

## 10. Audio Engine

### MVP

Use short, preloaded audio samples with lightweight real-time parameter adjustments.

- Sample playback
- Pitch variation
- Volume adjustment
- Stereo panning
- Concurrent voice limits
- Event cooldowns
- Master volume

### Future

Introduce procedural audio synthesis.

Potential techniques:

- Modal synthesis
- Filtered noise
- Damped oscillators
- Resonant filters
- Envelope shaping
- Material-specific impulse responses

Procedural synthesis should be introduced only where it noticeably improves the experience.

## 11. Project Structure

```text
sonicdesk/
├── Cargo.toml
├── README.md
├── PLAN.md
├── LICENSE
├── crates/
│   ├── sonicdesk-core/
│   ├── sonicdesk-audio/
│   ├── sonicdesk-daemon/
│   ├── sonicdesk-cli/
│   └── sonicdesk-platform/
│       ├── hyprland/
│       ├── sway/
│       └── mock/
├── assets/
│   └── soundpacks/
│       └── mechanical/
├── config/
│   └── default.toml
├── packaging/
├── scripts/
├── tests/
└── docs/
```

## 12. Configuration

Example `config.toml`:

```toml
[general]
enabled = true
volume = 0.25
profile = "mechanical"

[audio]
max_voices = 4
pitch_variation = 0.04
spatial_audio = true

[events.window_opened]
enabled = true
volume = 0.8

[events.window_closed]
enabled = true
volume = 0.7

[events.window_focused]
enabled = false

[events.workspace_changed]
enabled = true
cooldown_ms = 100

[events.window_snapped]
enabled = true
```

## 13. Command-Line Interface

```bash
sonicdesk start
sonicdesk stop
sonicdesk status
sonicdesk toggle
sonicdesk mute
sonicdesk reload
sonicdesk volume 25
sonicdesk profile mechanical
sonicdesk test window_opened
sonicdesk doctor
```

## 14. Performance Targets

These are engineering targets, not measured benchmarks.

| Metric | Target |
|---|---|
| Idle CPU | Below 0.1% |
| Active CPU | Below 1% during typical use |
| Resident memory | Below 15 MB where practical |
| Event-to-audio latency | Below 30 ms |
| Network usage | Zero |
| Background polling | None where event APIs exist |
| Concurrent audio voices | 4 by default |

Measure performance on documented hardware and audio configurations before publishing claims.

## 15. MVP Scope

The first release must include:

- Hyprland integration
- Event-driven background daemon
- Five or six supported desktop events
- One cohesive mechanical sound profile
- Randomized sound variation
- Event cooldowns
- Master volume
- Per-event configuration
- CLI controls
- Automatic startup support
- Clean shutdown and reconnection handling
- Installation documentation

### Explicitly Out of Scope

- Windows and macOS support
- Android support
- AI-generated sounds
- Cloud synchronization
- Sound marketplace
- Full graphical settings application
- Universal application event monitoring
- Complex procedural physics simulation

## 16. Development Roadmap

### Week 1 — Proof of Concept

- Connect to Hyprland IPC.
- Receive desktop events.
- Play a short audio sample.
- Measure event-to-audio latency.
- Create a mock event generator.

### Week 2 — Core Engine

- Implement normalized events.
- Build the audio mixer.
- Preload audio samples.
- Add pitch and volume variation.
- Implement event cooldowns.
- Add configuration parsing.

### Week 3 — Acoustic Identity

- Design the mechanical sound profile.
- Refine sound duration and loudness.
- Implement stereo positioning where supported.
- Test extended listening sessions.
- Remove distracting sounds.

### Week 4 — Public Release

- Implement CLI controls.
- Add systemd integration.
- Benchmark resource consumption.
- Package the application.
- Record demonstration videos.
- Publish source code and documentation.

### Post-MVP

- Sway integration
- Custom sound packs
- Procedural material synthesis
- KDE and GNOME adapters
- Native graphical settings
- Application-specific integrations

## 17. Testing Strategy

### Functional Testing

- Correct event mapping
- Configuration validation
- Audio device disconnection
- Compositor restarts
- Rapid event sequences
- Invalid sound assets
- Daemon shutdown

### Performance Testing

- Idle CPU and memory
- Event-to-audio latency
- Audio underruns
- Rapid workspace switching
- Long-running stability
- Resource consumption during mute

### Experience Testing

- Does the desktop feel more tactile?
- Are sounds consistent with their interactions?
- Does repetition become annoying?
- Do users leave SonicDesk enabled after several days?
- Which sounds do users disable first?

## 18. Privacy and Security

- No network connections.
- No keystroke recording.
- No screen recording.
- No clipboard access.
- No persistent activity history.
- No root privileges.
- No collection of window titles unless strictly required.
- No bypassing compositor security restrictions.

## 19. Licensing

Recommended:

- Source code: MIT or Apache-2.0.
- Original sound assets: CC0 or CC BY 4.0.

Every bundled sound must have documented licensing and provenance.

## 20. Launch Strategy

Create a 20–30 second demonstration showing identical desktop interactions with SonicDesk disabled and enabled.

Demonstrate:

1. Opening windows.
2. Closing windows.
3. Switching workspaces.
4. Interacting with window focus.
5. Changing the acoustic profile, if available.

Potential launch communities:

- r/unixporn
- r/linux
- r/hyprland
- r/rust
- Hacker News — Show HN
- GitHub

Suggested launch title:

**I built a lightweight sound engine that makes my Linux desktop feel like a physical machine.**

## 21. Validation Criteria

Before expanding the project:

- At least 10 independent users test the MVP.
- Several users voluntarily keep it enabled for a week.
- Users recognize a difference between SonicDesk and ordinary desktop event sounds.
- Resource consumption remains within acceptable limits.
- The experience remains satisfying after the initial novelty fades.

If users perceive SonicDesk as merely a desktop sound theme, improve contextual audio before adding more integrations.

## 22. Risks

| Risk | Mitigation |
|---|---|
| Sounds become annoying | Low volume, short samples, cooldowns |
| Existing sound themes offer similar functionality | Contextual material-based audio |
| Wayland restrictions | Compositor-specific adapters |
| Excessive resource usage | Event-driven architecture and preloaded samples |
| Feature creep | Strict MVP boundaries |
| Repetitive sounds | Controlled sample and pitch variation |
| Poor audio quality | Prioritize sound design over feature count |

## 23. Definition of Success

SonicDesk succeeds when users stop consciously noticing the individual sounds but miss the physical feedback when the application is disabled.

The objective is not to make a desktop sound louder.

It is to make a desktop feel real.
