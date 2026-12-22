use crate::audio::Mixer;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

pub struct Event {
    pub name: &'static str,
    #[cfg(any(target_os = "linux", test))]
    wire: &'static [u8],
    pcm: &'static [u8],
}
macro_rules! event {
    ($name:literal, $wire:literal) => {
        Event {
            name: $name,
            #[cfg(any(target_os = "linux", test))]
            wire: $wire,
            pcm: include_bytes!(concat!("../assets/soundpacks/mechanical/", $name, ".pcm")),
        }
    };
}

pub const EVENTS: [Event; 6] = [
    event!("window_opened", b"openwindow"),
    event!("window_closed", b"closewindow"),
    event!("window_focused", b"activewindowv2"),
    event!("workspace_changed", b"workspacev2"),
    event!("fullscreen_changed", b"fullscreen"),
    event!("window_moved", b"movewindowv2"),
];

#[cfg(any(target_os = "linux", test))]
#[derive(Default)]
pub struct Adapter {
    workspace: Option<i32>,
}
#[cfg(any(target_os = "linux", test))]
impl Adapter {
    pub fn parse(&mut self, line: &[u8]) -> Option<(usize, f32, f32)> {
        let split = line.iter().position(|&x| x == b'>')?;
        let wire = &line[..split];
        let data = line[split..].strip_prefix(b">>")?;
        let index = EVENTS.iter().position(|e| e.wire == wire)?;
        let first = data.split(|&b| b == b',').next()?;
        if first.is_empty() {
            return None;
        }
        let mut pan = 0.;
        let mut pitch = 1.;
        match wire {
            b"workspacev2" => {
                let id = std::str::from_utf8(first).ok()?.parse::<i32>().ok()?;
                if let Some(last) = self.workspace.replace(id) {
                    pan = 0.25 * id.saturating_sub(last).signum() as f32;
                }
            }
            b"fullscreen" => {
                pitch = match data {
                    b"1" => 1.06,
                    b"0" => 0.88,
                    _ => return None,
                }
            }
            _ => {}
        }
        Some((index, pan, pitch))
    }
}

#[derive(serde::Deserialize)]
struct Rule {
    enabled: bool,
    volume: f32,
    cooldown_ms: u64,
}

#[derive(serde::Deserialize)]
pub struct Config {
    pub general: General,
    audio: Audio,
    events: std::collections::BTreeMap<String, Rule>,
}

#[derive(serde::Deserialize)]
pub struct General {
    pub enabled: bool,
    pub volume: f32,
    profile: String,
}

#[derive(serde::Deserialize)]
struct Audio {
    max_voices: usize,
    pitch_variation: f32,
    spatial_audio: bool,
}

// The bundled defaults define all supported keys, including event names.
fn merge(base: &mut toml::Table, settings: toml::Table) -> Result<(), String> {
    for (key, value) in settings {
        let current = base
            .get_mut(&key)
            .ok_or_else(|| format!("unknown setting {key}"))?;
        match (current, value) {
            (toml::Value::Table(table), toml::Value::Table(overrides)) => merge(table, overrides)?,
            (field, value) => *field = value,
        }
    }
    Ok(())
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut settings: toml::Table = toml::from_str(include_str!("../config/default.toml"))
            .expect("invalid embedded config");
        match fs::read_to_string(path) {
            Ok(text) => merge(
                &mut settings,
                toml::from_str(&text).map_err(|e| e.to_string())?,
            )?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
        let cfg: Self = settings
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())?;
        if cfg.general.profile != "mechanical" {
            return Err("unknown profile".into());
        }
        if !(0.0..=1.0).contains(&cfg.general.volume) {
            return Err("invalid volume".into());
        }
        if !(1..=16).contains(&cfg.audio.max_voices) {
            return Err("invalid max_voices".into());
        }
        if !(0.0..=0.25).contains(&cfg.audio.pitch_variation) {
            return Err("invalid pitch_variation".into());
        }
        for event in &EVENTS {
            let rule = cfg.events.get(event.name).ok_or("missing event")?;
            if !(0.0..=1.0).contains(&rule.volume) || rule.cooldown_ms > 60000 {
                return Err(format!("invalid settings for {}", event.name));
            }
        }
        Ok(cfg)
    }
}

pub struct Engine {
    pub log: crate::diagnostics::Diagnostics,
    pub config: Config,
    mixer: Option<Mixer>,
    failed: Option<Instant>,
    last: [Option<Instant>; EVENTS.len()],
    random: u32,
}
impl Engine {
    pub fn new(config: Config) -> Result<Self, String> {
        for e in &EVENTS {
            if e.pcm.is_empty()
                || e.pcm.len() % 2 != 0
                || e.pcm.len() > 96000
                || e.pcm.iter().all(|&x| x == 0)
            {
                return Err(format!("invalid sample: {}", e.name));
            }
        }
        Ok(Self {
            config,
            log: crate::diagnostics::Diagnostics::new(),
            mixer: None,
            failed: None,
            last: [None; EVENTS.len()],
            random: std::process::id(),
        })
    }
    // Independent small variations for each contact.
    fn jitter(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.random as f32 / u32::MAX as f32) * 2. - 1.
    }
    pub fn reload(&mut self, path: &Path) -> Result<(), String> {
        self.config =
            Config::load(path).inspect_err(|_| self.log.record("Configuration rejected"))?;
        self.log.record("Configuration loaded");
        Ok(())
    }
    pub fn audio_status(&self) -> &'static str {
        if self.failed.is_some() {
            "unavailable"
        } else if self.mixer.is_some() {
            "ready"
        } else {
            "standby"
        }
    }

    pub fn idle_deadline(&mut self, now: Instant) -> Option<Instant> {
        let deadline = self.mixer.as_mut()?.release_idle(now);
        if deadline.is_none() {
            self.mixer = None;
        }
        deadline
    }

    pub fn silence(&mut self) -> Result<(), String> {
        self.last.fill(None);
        if !self.config.general.enabled || self.config.general.volume == 0. {
            self.mixer = None;
        }
        if let Some(m) = &mut self.mixer
            && let Err(e) = m.silence()
        {
            self.mixer = None;
            return Err(e);
        }
        Ok(())
    }
    pub fn trigger(
        &mut self,
        index: usize,
        pan: f32,
        base: f32,
        preview: bool,
    ) -> Result<(), String> {
        let cfg = &self.config;
        let rule = &cfg.events[EVENTS[index].name];
        if !cfg.general.enabled || cfg.general.volume == 0. || rule.volume == 0. {
            return Err("muted".into());
        }
        if !preview && !rule.enabled {
            return Ok(());
        }
        let now = Instant::now();
        if self.last[index]
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(rule.cooldown_ms))
        {
            return Err("cooldown".into());
        }
        let pan = if cfg.audio.spatial_audio { pan } else { 0. };
        let gain = cfg.general.volume * rule.volume;
        let gain = gain * (0.94 + 0.06 * self.jitter());
        let pitch = base * (1. + self.config.audio.pitch_variation * self.jitter());
        if self
            .failed
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
        {
            return Err("audio unavailable".into());
        }
        if self.mixer.is_none() {
            self.mixer = Some(Mixer::open().inspect_err(|_| {
                self.log.record("Audio initialization failed");
                self.failed = Some(now);
            })?);
            if self.failed.take().is_some() {
                self.log.record("Audio recovered");
            }
        }
        let mixer = self.mixer.as_mut().unwrap();
        match mixer.play(
            EVENTS[index].pcm,
            gain,
            pitch,
            pan,
            self.config.audio.max_voices,
        ) {
            Ok(true) => {
                self.last[index] = Some(now);
                Ok(())
            }
            Ok(false) => Err("voice limit".into()),
            Err(e) => {
                self.mixer = None;
                self.log.record("Audio playback failed");
                self.failed = Some(now);
                Err(e)
            }
        }
    }
}

#[test]
fn mapping() {
    let mut adapter = Adapter::default();
    for (i, line) in [
        "openwindow>>abc,1,class,title",
        "closewindow>>abc",
        "activewindowv2>>abc",
        "workspacev2>>4,dev",
        "fullscreen>>1",
        "movewindowv2>>abc,1,dev",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(adapter.parse(line.as_bytes()).unwrap().0, i);
    }
    for line in [
        "activewindow>>class,title",
        "activewindowv2>>",
        "workspace>>4",
        "fullscreen>>x",
        "other",
        "closewindow>abc",
    ] {
        assert!(adapter.parse(line.as_bytes()).is_none());
    }
    assert_eq!(adapter.parse(b"workspacev2>>1,foo").unwrap().1, -0.25);
    assert_eq!(adapter.parse(b"fullscreen>>0").unwrap().2, 0.88);
}
